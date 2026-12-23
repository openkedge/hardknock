.PHONY: preview build lint
preview:
	@cat chapters > product
build:
	@grep -v '^draft-' chapters | sort > product
lint:
	@echo lint > product
