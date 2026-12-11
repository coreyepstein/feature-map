<!-- feature-map:start -->
## Feature Map

This workspace tracks product features in `.feature-map/features/<area>/<id>.md` (format in `FORMAT.md`).

- Find feature ownership: `feature-map which <path>` or `feature-map search "<query>"`
- Update a record atomically: `feature-map annotate <id> --add-path <prefix> --note "<change>" --reindex`
- Record a real check run: `feature-map record-check <id> "<check-name>" pass|fail --evidence <url> --by <actor>`
- Validate and rebuild index: `feature-map validate --reindex`
<!-- feature-map:end -->
