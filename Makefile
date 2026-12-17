PREFIX ?= /usr/local
BINDIR = $(DESTDIR)$(PREFIX)/bin
DOCDIR = $(DESTDIR)$(PREFIX)/share/doc/mdview

.PHONY: build test install install-only

build:
	cargo build --release --locked --target-dir target

test:
	cargo test --release --locked --target-dir target

install: build
	$(MAKE) install-only

# Keep the build unprivileged when only the destination needs sudo.
install-only:
	mkdir -p "$(BINDIR)" "$(DOCDIR)/Vendor"
	install -m 644 README.md LICENSE "$(DOCDIR)/"
	install -m 644 Vendor/LICENSE Vendor/LICENSE-ratatui Vendor/NOTICE "$(DOCDIR)/Vendor/"
	install -m 755 target/release/mdview "$(BINDIR)/mdview"
