# Release verification reference

Binary releases are pending. Use the [source installation](../README.md#try-it).
The following procedure is for release operators once a signed release
exists. It requires GitHub CLI 2.97.0 or newer.

```bash
set -euo pipefail

VERSION='<version>'
TAG="v$VERSION"
REPOSITORY='openkedge/hardknock'

[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]

GH_VERSION="$(gh --version | sed -n '1s/^gh version \([^ ]*\).*/\1/p')"
[[ "$GH_VERSION" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)([-+].*)?$ ]]
GH_MAJOR="${BASH_REMATCH[1]}"
GH_MINOR="${BASH_REMATCH[2]}"
if (( GH_MAJOR < 2 ||
      (GH_MAJOR == 2 && GH_MINOR < 97) )); then
  echo "GitHub CLI 2.97.0 or newer is required." >&2
  exit 1
fi

gh release download "$TAG" \
  --repo "$REPOSITORY" \
  --pattern 'install-hardknock' \
  --pattern 'install-hardknock.sha256'
gh release verify-asset "$TAG" install-hardknock --repo "$REPOSITORY"
gh release verify-asset "$TAG" install-hardknock.sha256 --repo "$REPOSITORY"

TAG_OBJECT="$(
  gh api "repos/$REPOSITORY/git/ref/tags/$TAG" \
    --jq 'select(.object.type == "tag") | .object.sha'
)"
STABLE_TAG_COMMIT="$(
  gh api "repos/$REPOSITORY/git/tags/$TAG_OBJECT" \
    --jq "select(
      .tag == \"$TAG\" and
      .verification.verified == true and
      .verification.reason == \"valid\" and
      .object.type == \"commit\"
    ) | .object.sha"
)"
DEFAULT_BRANCH="$(gh api "repos/$REPOSITORY" --jq '.default_branch')"
SOURCE_REF="refs/heads/$DEFAULT_BRANCH"
SIGNER_WORKFLOW='openkedge/hardknock/.github/workflows/release.yml'
PREDICATE_TYPE='https://openkedge.dev/hardknock/release-publication/v1'
SLSA_PREDICATE_TYPE='https://slsa.dev/provenance/v1'
ATTESTATION_LIMIT=100

[[ "$TAG_OBJECT" =~ ^[0-9a-f]{40}$ ]]
[[ "$STABLE_TAG_COMMIT" =~ ^[0-9a-f]{40}$ ]]
[[ "$DEFAULT_BRANCH" =~ ^[A-Za-z0-9._/-]+$ ]]

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{ print $1 }'
  else
    shasum -a 256 "$1" | awk '{ print $1 }'
  fi
}

verify_publication_attestations() {
  local asset="$1"
  local digest="$2"
  local query row slsa_count strict_row

  [[ "$asset" =~ ^[A-Za-z0-9._-]+$ ]]
  [[ "$digest" =~ ^[0-9a-f]{64}$ ]]
  query="$(
    cat <<EOF
. as \$results
| select((\$results | type) == "array")
| select(
    (\$results | length) > 0 and
    (\$results | length) < $ATTESTATION_LIMIT
  )
| [\$results[]
    | .verificationResult as \$verification
    | \$verification.statement.predicate as \$predicate
    | select(
        (\$predicate | type) == "object" and
        \$predicate.channel == "stable" and
        \$predicate.release_tag == "$TAG"
      )
    | {
        predicate: \$predicate,
        source_ref: \$verification.signature.certificate.sourceRepositoryRef,
        source_digest:
          \$verification.signature.certificate.sourceRepositoryDigest,
        signer_digest:
          \$verification.signature.certificate.buildSignerDigest
      }]
| unique
| select(length == 1)
| .[0]
| select(
    .predicate.schema == "hardknock-release-publication-v1" and
    .predicate.artifact_source_commit == "$STABLE_TAG_COMMIT" and
    .predicate.asset_digests["$asset"] == "$digest" and
    .predicate.workflow_source_ref == "$SOURCE_REF" and
    (.predicate.workflow_source_commit | test("^[0-9a-f]{40}$")) and
    .source_ref == .predicate.workflow_source_ref and
    .source_digest == .predicate.workflow_source_commit and
    .signer_digest == .predicate.workflow_source_commit
  )
| [.source_ref, .source_digest]
| @tsv
EOF
  )"

  # Discover one exact predicate/source tuple; identical retries collapse.
  row="$(
    gh attestation verify "$asset" \
      --repo "$REPOSITORY" \
      --limit "$ATTESTATION_LIMIT" \
      --signer-workflow "$SIGNER_WORKFLOW" \
      --deny-self-hosted-runners \
      --predicate-type "$PREDICATE_TYPE" \
      --format json \
      --jq "$query"
  )"
  [[ "$row" == "$SOURCE_REF"$'\t'* ]]
  VERIFIED_SOURCE_REF="${row%%$'\t'*}"
  VERIFIED_SOURCE_COMMIT="${row#*$'\t'}"
  [[ "$VERIFIED_SOURCE_COMMIT" =~ ^[0-9a-f]{40}$ ]]

  # Bind the custom predicate and standard provenance to that exact run.
  strict_row="$(
    gh attestation verify "$asset" \
      --repo "$REPOSITORY" \
      --limit "$ATTESTATION_LIMIT" \
      --signer-workflow "$SIGNER_WORKFLOW" \
      --deny-self-hosted-runners \
      --source-ref "$VERIFIED_SOURCE_REF" \
      --source-digest "$VERIFIED_SOURCE_COMMIT" \
      --signer-digest "$VERIFIED_SOURCE_COMMIT" \
      --predicate-type "$PREDICATE_TYPE" \
      --format json \
      --jq "$query"
  )"
  [[ "$strict_row" == "$row" ]]
  slsa_count="$(
    gh attestation verify "$asset" \
      --repo "$REPOSITORY" \
      --limit "$ATTESTATION_LIMIT" \
      --signer-workflow "$SIGNER_WORKFLOW" \
      --deny-self-hosted-runners \
      --source-ref "$VERIFIED_SOURCE_REF" \
      --source-digest "$VERIFIED_SOURCE_COMMIT" \
      --signer-digest "$VERIFIED_SOURCE_COMMIT" \
      --predicate-type "$SLSA_PREDICATE_TYPE" \
      --format json \
      --jq "select(
        (type == \"array\") and
        (length > 0) and
        (length < $ATTESTATION_LIMIT)
      ) | length"
  )"
  [[ "$slsa_count" =~ ^[1-9][0-9]*$ ]]
}

BOOTSTRAP_SHA256="$(sha256_file install-hardknock)"
CHECKSUM_SHA256="$(sha256_file install-hardknock.sha256)"
verify_publication_attestations install-hardknock "$BOOTSTRAP_SHA256"
BOOTSTRAP_PROMOTION_COMMIT="$VERIFIED_SOURCE_COMMIT"
verify_publication_attestations install-hardknock.sha256 "$CHECKSUM_SHA256"
[[ "$VERIFIED_SOURCE_COMMIT" == "$BOOTSTRAP_PROMOTION_COMMIT" ]]

CURRENT_DEFAULT_BRANCH="$(gh api "repos/$REPOSITORY" --jq '.default_branch')"
[[ "$CURRENT_DEFAULT_BRANCH" == "$DEFAULT_BRANCH" ]]
ENCODED_DEFAULT_BRANCH="$(
  python3 -c \
    'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1], safe=""))' \
    "$DEFAULT_BRANCH"
)"
DEFAULT_BRANCH_HEAD="$(
  gh api "repos/$REPOSITORY/branches/$ENCODED_DEFAULT_BRANCH" \
    --jq '.commit.sha'
)"
[[ "$DEFAULT_BRANCH_HEAD" =~ ^[0-9a-f]{40}$ ]]
BRANCH_BINDING="$(
  gh api \
    "repos/$REPOSITORY/compare/$BOOTSTRAP_PROMOTION_COMMIT...$DEFAULT_BRANCH_HEAD" \
    --jq '[.status, .merge_base_commit.sha, .head_commit.sha] | join("|")'
)"
case "$BRANCH_BINDING" in
  "ahead|$BOOTSTRAP_PROMOTION_COMMIT|$DEFAULT_BRANCH_HEAD" | \
    "identical|$BOOTSTRAP_PROMOTION_COMMIT|$DEFAULT_BRANCH_HEAD") ;;
  *)
    echo "Attested promotion commit is not in current default-branch history." >&2
    exit 1
    ;;
esac

EXPECTED="$(awk 'NR == 1 { print $1 }' install-hardknock.sha256)"
[[ "$BOOTSTRAP_SHA256" == "$EXPECTED" ]]

chmod 0755 install-hardknock
```

Install the verified release for a workstation:

```bash
./install-hardknock --version "$VERSION" --dry-run --json
./install-hardknock --version "$VERSION"
"$HOME/.local/bin/hardknock" setup \
  --agent auto \
  --mode workstation \
  --non-interactive \
  --start \
  --json
"$HOME/.local/bin/hardknock" --json doctor --strict
```

The installer accepts the official HTTPS release location or an absolute local
mirror, verifies the selected archive checksum and contents, and installs only
`hardknock` and `hk-effect`. Official downloads also require GitHub CLI to bind
the archive to the requested release tag and verify an attestation from
Hardknock's release workflow. Stable releases additionally require a checked
promotion record covering immutable-release configuration and all production
evidence gates. Attestation lookups request the GitHub CLI 2.97.0 maximum of
100 results and fail closed at saturation before collapsing byte-identical
predicate and signed source-binding tuples.

An agentic installer can keep every step noninteractive and machine-readable:

```bash
VERSION='<version>'
./install-hardknock \
  --version "$VERSION" \
  --prefix "$HOME/.local" \
  --no-modify-path \
  --json

"$HOME/.local/bin/hardknock" setup \
  --agent auto \
  --mode ci \
  --non-interactive \
  --start \
  --json
```

Use `--dry-run --json` on either installer or setup to inspect every planned
change. `hardknock upgrade` creates a verified recovery point and refreshes
managed configuration after the binary is replaced. `hardknock repair`
revalidates owned files. `hardknock uninstall` removes managed adapters and
service files while preserving the data home; `--remove-data` is a separate
explicit action. Offline mirrors report checksum-only provenance, and
`--no-verify-provenance` is the explicit escape hatch for a custom HTTPS
source. See [production operations](operations.md).
