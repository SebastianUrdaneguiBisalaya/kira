.DEFAULT_GOAL := help
.PHONY: help install dev web www build check lint format format-check typecheck clippy test bindings ui-add clean

SHADCN := bunx --bun shadcn@4.24.1

help: ## List the available commands
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F ':.*## ' '{printf "  make %-14s %s\n", $$1, $$2}'

install: ## Install JavaScript and Rust dependencies
	bun install
	cargo fetch

dev: ## Run the desktop app in development mode
	bun run dev

www: ## Run the website in development mode
	bun run --cwd apps/www dev

web: ## Run only the frontend in the browser
	bun run --cwd apps/desktop dev

build: ## Build the desktop installers for this OS
	bun run build

check: lint format-check typecheck clippy test ## Run every check required before a pull request

lint: ## Lint TypeScript
	bun run lint

format: ## Format TypeScript and Rust
	bun run format
	cargo fmt --all

format-check: ## Check formatting without writing
	bun run format:check
	cargo fmt --all --check

typecheck: ## Type-check TypeScript
	bun run typecheck

clippy: ## Lint Rust
	cargo clippy --workspace --all-targets -- -D warnings

test: ## Run Rust tests
	cargo test --workspace

bindings: ## Regenerate the TypeScript types from Rust
	KIRA_UPDATE_BINDINGS=1 cargo test -p kira-desktop typescript_types

ui-add: ## Add shadcn components: make ui-add c="switch tabs"
	@test -n "$(c)" || { echo 'usage: make ui-add c="switch tabs"'; exit 1; }
	$(SHADCN) add $(c) -c apps/desktop

clean: ## Delete build output
	rm -rf target apps/desktop/dist
