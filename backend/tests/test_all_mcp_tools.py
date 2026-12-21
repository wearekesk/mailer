#!/usr/bin/env python3
"""End-to-end smoke test for every MCP tool.

Discovers the server's tools (`tools/list`) and calls each one with arguments
synthesized from its input schema. Ids returned by create/list/get tools are
chained into later calls (e.g. `create_brand` → `brand_id` for every brand
tool, `list_suppression` → `suppression_id` for `delete_suppression`), and
everything created is deleted again at the end.

Environment:
  MAILER_API_KEY  (required) API key of a main user; sent as X-Api-Key.
  MAILER_URL      MCP endpoint, default http://localhost:3000/v1/mcp.
  MCP_SKIP        Comma-separated tool names to skip. Tools that send real
                  email (`send_*`) are skipped unless MCP_ALLOW_SEND=1.
  MCP_SEED_IDS    Optional JSON object of known ids to start from, e.g.
                  '{"brand_id": "<opaque id>"}' (used when no create tool
                  provides them).

Exit code 0 when every non-skipped tool was called and succeeded.
"""

import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

BASE_URL = os.environ.get("MAILER_URL", "http://localhost:3000/v1/mcp")
API_KEY = os.environ.get("MAILER_API_KEY", "")
RUN = str(int(time.time()))

# Phases, in execution order.
CREATE, READ, MODIFY, CLEAR, DELETE = range(5)

VERB_PHASES = [
    (re.compile(r"^(create|add|subscribe|import|duplicate)_?"), CREATE),
    (re.compile(r"^(list|get|count|query|search|check|preview|export|compile)_?"), READ),
    (re.compile(r"^(clear|purge|unsubscribe)_?"), CLEAR),
    (re.compile(r"^(delete|remove)_"), DELETE),
]

# Values for well-known argument names.
SAMPLES = {
    "email": f"mcp-{RUN}@example.com",
    "emails": [f"mcp-{RUN}-a@example.com", f"mcp-{RUN}-b@example.com"],
    "domain": f"mcp-{RUN}.example",
    "domains": [f"mcp-{RUN}-x.example"],
    "name": f"MCP Test {RUN}",
    "title": f"MCP Campaign {RUN}",
    "subject": "MCP subject",
    "from_name": "MCP Tester",
    "from_email": "mcp-test@example.com",
    "reply_to": "reply@example.com",
    "html_text": "<p>Hello from MCP</p>",
    "plain_text": "Hello from MCP",
    "webhook_url": "https://example.com/mailer-webhook",
    "notification_email": "ops@example.com",
    "query": "mcp",
    "consent": {
        "processing": True,
        "marketing": False,
        "given_at": "2026-01-01T00:00:00Z",
        "text": "I agree to the processing of my data.",
    },
}
# Preferred enum values by argument name. A form needs no list with `never`.
ENUM_PREFERENCE = {"action": "webhook", "trigger": "subscribe", "subscribe_mode": "never"}


class McpClient:
    def __init__(self, base_url, api_key):
        self.base_url = base_url
        self.api_key = api_key
        self.session_id = None
        self.req_id = 0

    def _send(self, payload, notify=False):
        if not notify:
            self.req_id += 1
            payload["id"] = self.req_id
        headers = {
            "Content-Type": "application/json",
            "Accept": "application/json, text/event-stream",
            "X-Api-Key": self.api_key,
        }
        if self.session_id:
            headers["mcp-session-id"] = self.session_id
        req = urllib.request.Request(
            self.base_url, data=json.dumps(payload).encode(), headers=headers
        )
        with urllib.request.urlopen(req, timeout=60) as resp:
            if not self.session_id:
                self.session_id = resp.headers.get("mcp-session-id")
            body = resp.read().decode()
        if notify:
            return None
        if body.lstrip().startswith("{"):
            return json.loads(body)
        for line in body.splitlines():
            if line.startswith("data:") and line[5:].strip().startswith("{"):
                msg = json.loads(line[5:].strip())
                if msg.get("id") == payload["id"]:
                    return msg
        return None

    def initialize(self):
        res = self._send({
            "jsonrpc": "2.0",
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "mailer-mcp-test", "version": "1.0.0"},
            },
        })
        self._send({"jsonrpc": "2.0", "method": "notifications/initialized"}, notify=True)
        return res

    def list_tools(self):
        tools, cursor = [], None
        while True:
            params = {"cursor": cursor} if cursor else {}
            res = self._send({"jsonrpc": "2.0", "method": "tools/list", "params": params})
            result = res["result"]
            tools.extend(result["tools"])
            cursor = result.get("nextCursor")
            if not cursor:
                return tools

    def call_tool(self, name, args):
        return self._send({
            "jsonrpc": "2.0",
            "method": "tools/call",
            "params": {"name": name, "arguments": args},
        })


def parse_tool_result(res):
    if not res:
        return False, "No response"
    if "error" in res:
        return False, f"RPC error: {res['error']}"
    result = res.get("result", {})
    if result.get("isError"):
        content = result.get("content", [])
        return False, f"Tool error: {content[0].get('text') if content else 'unknown'}"
    if "structuredContent" in result:
        return True, result["structuredContent"]
    content = result.get("content", [])
    text = content[0].get("text") if content else ""
    try:
        return True, json.loads(text)
    except Exception:
        return True, text


def singular(word):
    if word.endswith("ies"):
        return word[:-3] + "y"
    if word.endswith("s") and not word.endswith("ss"):
        return word[:-1]
    return word


def verb_and_entity(tool_name):
    """`list_lists_for_brand` → ('list', 'list'); `toggle_rule` → ('toggle', 'rule')."""
    verb, _, rest = tool_name.partition("_")
    rest = rest.split("_for_")[0].split("_from_")[0]
    return verb, singular(rest) if rest else verb


def phase_of(tool_name):
    for pattern, phase in VERB_PHASES:
        if pattern.match(tool_name):
            return phase
    return MODIFY


def resolve(schema, root):
    """Follow a local `$ref` and unwrap `anyOf/oneOf [X, null]`."""
    seen = 0
    while isinstance(schema, dict) and seen < 10:
        seen += 1
        if "$ref" in schema:
            path = schema["$ref"].lstrip("#/").split("/")
            node = root
            for p in path:
                node = node.get(p, {})
            schema = node
            continue
        for key in ("anyOf", "oneOf"):
            branches = schema.get(key, [])
            options = [s for s in branches if s.get("type") != "null"]
            # Only unwrap nullable unions (`X | null`), not enums.
            if len(options) == 1 and len(branches) == 2:
                schema = options[0]
                break
        else:
            return schema
    return schema


def enum_values(schema):
    if "enum" in schema:
        return schema["enum"]
    if "const" in schema:
        return [schema["const"]]
    values = []
    for key in ("oneOf", "anyOf"):
        for option in schema.get(key, []):
            values.extend(enum_values(option))
    return values


class Runner:
    def __init__(self, client, tools):
        self.client = client
        self.tools = {t["name"]: t for t in tools}
        self.ids = {}          # "brand_id" -> latest id
        self.created = {}      # "brand" -> [ids created by this run], creation order
        self.passed, self.failed, self.skipped = set(), {}, set()

    # ── argument synthesis ───────────────────────────────────────────────
    def build_args(self, tool):
        schema = tool.get("inputSchema", {}) or {}
        props = schema.get("properties", {}) or {}
        required = set(schema.get("required", []) or [])
        args = {}
        for name, raw in props.items():
            prop = resolve(raw, schema)
            if name.endswith("_id"):
                if name in self.ids:
                    if name in required or name == "brand_id":
                        args[name] = self.ids[name]
                elif name in required:
                    return None  # dependency not available yet
                continue
            if name.endswith("_ids"):
                key = name[:-1]
                if key in self.ids:
                    args[name] = [self.ids[key]]
                elif name in required:
                    return None
                continue
            values = enum_values(prop)
            if values:
                preferred = ENUM_PREFERENCE.get(name)
                args[name] = preferred if preferred in values else values[0]
            elif name in SAMPLES:
                args[name] = SAMPLES[name]
            elif name in required:
                args[name] = self.fallback(prop)
        return args

    @staticmethod
    def fallback(prop):
        t = prop.get("type")
        if isinstance(t, list):
            t = next((x for x in t if x != "null"), "string")
        return {"integer": 1, "number": 1, "boolean": True, "array": [], "object": {}}.get(
            t, "mcp-test"
        )

    # ── id harvesting ────────────────────────────────────────────────────
    def remember(self, entity, value, created):
        key = f"{entity}_id"
        if created or key not in self.ids:
            self.ids[key] = value
        if created and value not in self.created.setdefault(entity, []):
            self.created[entity].append(value)

    def harvest(self, tool_name, data):
        verb, entity = verb_and_entity(tool_name)
        created = phase_of(tool_name) == CREATE
        if isinstance(data, list):
            if data and isinstance(data[0], dict) and isinstance(data[0].get("id"), str):
                self.remember(entity, data[0]["id"], False)
            return
        if not isinstance(data, dict):
            return
        if isinstance(data.get("id"), str):
            self.remember(entity, data["id"], created)
        for key, value in data.items():
            if key.endswith("_id") and isinstance(value, str) and key != "brand_id":
                self.remember(key[:-3], value, created and key == f"{entity}_id")
            elif isinstance(value, list) and value and isinstance(value[0], dict):
                first = value[0].get("id")
                if isinstance(first, str):
                    self.remember(singular(key), first, False)

    # ── execution ────────────────────────────────────────────────────────
    def call(self, name, args):
        print(f"\n[TEST] {name} {json.dumps(args)[:160]}")
        ok, data = parse_tool_result(self.client.call_tool(name, args))
        if ok:
            print(f"  OK   {str(data)[:160]}")
            self.passed.add(name)
            self.harvest(name, data)
        else:
            print(f"  FAIL {data}")
            self.failed[name] = data
        return ok, data

    def run_phase(self, names):
        pending = list(names)
        while pending:
            progressed = False
            for name in list(pending):
                args = self.build_args(self.tools[name])
                if args is None:
                    continue
                pending.remove(name)
                progressed = True
                self.call(name, args)
            if not progressed:
                break
        return pending

    def delete_order(self, names):
        """Children first: reverse order of first creation; brand last."""
        order = list(self.created)

        def key(name):
            _, entity = verb_and_entity(name)
            return -order.index(entity) if entity in order else -len(order)

        return sorted(names, key=key)

    def run(self, skip):
        by_phase = {p: [] for p in range(5)}
        for name in self.tools:
            if name in skip:
                self.skipped.add(name)
            else:
                by_phase[phase_of(name)].append(name)
        # Brand first so everything else can chain off it.
        by_phase[CREATE].sort(key=lambda n: (n != "create_brand", n))

        untested = []
        for phase in (CREATE, READ, MODIFY):
            untested += self.run_phase(by_phase[phase])

        # Entries we only discovered (e.g. suppression rows) are deleted
        # before the clear_* tools empty their collections.
        leaf = [n for n in by_phase[DELETE] if verb_and_entity(n)[1] not in self.created]
        untested += self.run_phase(leaf)
        untested += self.run_phase(by_phase[CLEAR])

        # Deletes: one call per id created by this run, children first.
        for name in self.delete_order([n for n in by_phase[DELETE] if n not in leaf]):
            _, entity = verb_and_entity(name)
            ids = list(reversed(self.created.get(entity, [])))
            if not ids and f"{entity}_id" in self.ids:
                ids = [self.ids[f"{entity}_id"]]
            if not ids:
                untested.append(name)
                continue
            for value in ids:
                self.ids[f"{entity}_id"] = value
                args = self.build_args(self.tools[name])
                if args is None:
                    untested.append(name)
                    break
                self.call(name, args)
        return untested


def main():
    if not API_KEY:
        print("Set MAILER_API_KEY to the API key of a main user.", file=sys.stderr)
        sys.exit(2)
    skip = {s.strip() for s in os.environ.get("MCP_SKIP", "").split(",") if s.strip()}

    client = McpClient(BASE_URL, API_KEY)
    print(f"Connecting to {BASE_URL} ...")
    try:
        client.initialize()
        tools = client.list_tools()
    except urllib.error.HTTPError as e:
        print(f"MCP handshake failed: HTTP {e.code} {e.read().decode()[:200]}", file=sys.stderr)
        sys.exit(2)
    print(f"Session {client.session_id}; discovered {len(tools)} tools.")
    if os.environ.get("MCP_ALLOW_SEND") != "1":
        skip |= {t["name"] for t in tools if t["name"].startswith("send_")}

    runner = Runner(client, tools)
    seed = os.environ.get("MCP_SEED_IDS")
    if seed:
        runner.ids.update(json.loads(seed))
    untested = sorted(set(runner.run(skip)))

    print("\n" + "=" * 60)
    print(f"Tools discovered: {len(tools)}")
    print(f"Passed:           {len(runner.passed)}")
    print(f"Failed:           {len(runner.failed)} {sorted(runner.failed) or ''}")
    print(f"Skipped:          {len(runner.skipped)} {sorted(runner.skipped) or ''}")
    print(f"Not runnable:     {len(untested)} {untested or ''}")
    sys.exit(0 if not runner.failed and not untested else 1)


if __name__ == "__main__":
    main()
