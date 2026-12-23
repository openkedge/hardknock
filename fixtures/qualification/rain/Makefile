.PHONY: preview build lint
preview:
	@head -1 readings > product
build:
	@awk '{sum[$$1]+=$$2} END {for (s in sum) print s,sum[s]}' readings | sort > product
lint:
	@echo lint > product
