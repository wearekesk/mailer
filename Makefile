# Mailer — local dev tasks.

.PHONY: help
help:
	@echo "make backend          cargo run (backend/)"
	@echo "make frontend         bun dev (frontend/)"
	@echo "make codegen          regenerate the frontend SDK from the running backend (introspection)"
	@echo "make check            fmt + clippy + tests (backend) and lint/typecheck (frontend)"
	@echo "make up               docker compose up --build"

.PHONY: backend
backend:
	cd backend && cargo run --bin mailer

.PHONY: frontend
frontend:
	cd frontend && bun dev

.PHONY: codegen
codegen:
	cd frontend && bun run codegen

.PHONY: check
check:
	cd backend && cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test
	cd frontend && bun run lint && bunx tsc --noEmit

.PHONY: up
up:
	docker compose up --build
