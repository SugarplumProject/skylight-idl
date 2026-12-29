# List available recipes
default:
    @just --list

# Run every check
check: check-commit clippy test check-docs

# What the commit hook runs: the checks that take seconds
check-commit: check-links
    cargo fmt -- --check

# Clippy for everything, and for the library as other programs use it
clippy:
    cargo clippy --locked --all-targets -- -D warnings
    cargo clippy --locked --all-targets --no-default-features -- -D warnings

# Run the tests, and those of the library as other programs use it
test:
    cargo test --locked
    cargo test --locked --no-default-features

# Check rustdoc, without keeping it
check-docs:
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --document-private-items

# Check the links between the files and to their headings; `just check-links --web` also checks web links
check-links mode="":
    #!/usr/bin/env bash
    set -euo pipefail
    offline=(--offline)
    case "{{ mode }}" in
        '') ;;
        --web) offline=() ;;
        *) echo 'Usage: just check-links [--web]' >&2; exit 2 ;;
    esac
    files=()
    while IFS= read -r -d '' file; do
        if [[ -f $file ]]; then files+=("$file"); fi
    done < <(git ls-files -coz --exclude-standard -- '*.md')
    if ((${#files[@]} == 0)); then echo 'check-links: git listed no Markdown files' >&2; exit 1; fi
    lychee "${offline[@]}" --include-fragments --no-progress -- "${files[@]}"

# Use the Git hook in scripts/git-hooks (once per clone)
install-git-hooks:
    git config core.hooksPath scripts/git-hooks
