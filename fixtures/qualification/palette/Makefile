.PHONY: preview release lint
preview:
	@cat colors > product
release:
	@awk '{print "--"$$1": "$$2";"}' colors > product
lint:
	@echo lint > product
