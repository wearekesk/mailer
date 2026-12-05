# Mailer — local dev tasks.

.PHONY: help
help:
	@echo "make backend          cargo run (backend/)"
	@echo "make frontend         bun dev (frontend/)"
	@echo "make schema           export GraphQL SDL to frontend/schema.graphql"
	@echo "make check            fmt + clippy + tests (backend) and lint/typecheck (frontend)"
	@echo "make up               docker compose up --build"

.PHONY: backend
backend:
	cd backend && cargo run --bin mailer

.PHONY: frontend
frontend:
	cd frontend && bun dev

.PHONY: schema
schema:
	cd backend && cargo run --bin export_schema -- ../frontend/schema.graphql

.PHONY: check
check:
	cd backend && cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test
	cd frontend && bun run lint && bunx tsc --noEmit

.PHONY: up
up:
	docker compose up --build
