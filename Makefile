include standards/make/common.mk

.PHONY: dependencies
setup: dependencies
dependencies:
	node -e 'if (process.versions.node.split(".")[0] !== "24") process.exit(1)'
	cargo fetch --locked
	npm ci --ignore-scripts
	npx playwright install chromium
