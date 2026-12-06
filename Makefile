.PHONY: run test build docker-run

run:
	cargo run --release

test:
	cargo test

build:
	cargo build --release

docker-run:
	docker build -t yubi-illiquid-valuation . && docker run --rm yubi-illiquid-valuation
