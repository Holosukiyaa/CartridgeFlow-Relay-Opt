# Durable records and artifacts (T04)

`serve --cards-root <directory> [--bindings <file>] --runs-root <directory>` opts in.
The root must exist; empty roots can initialize, nonempty roots must be valid current stores. Every session, including readers,
holds a native OS exclusive lock. A second process fails without deleting/stealing the lock; OS process exit releases it.
Without runs-root the default three/four tools, T03 in-memory reports and behavior remain unchanged.

## Acceptance and layout

Each store permits 32 permanent IDs, no eviction, TTL, automatic retry or recovery. After admission checks and before any external
process starts, write and sync immutable intent. IDs match `[A-Za-z0-9_.-]{1,128}`; even `.`/`..` are legal, never direct paths.
The directory key is lowercase SHA256 hex of UTF-8 ID. Layout: store marker/lock, `runs/<hash>/intent.json`, `record.json`,
and generated `artifacts/0001.bin` names. No original inputs, bindings, source absolute paths or environment are persisted.

Files are single JSON envelopes `{schema,payload,digest}`. Schema is `relay.intent/1` or `relay.record/1`; digest is the existing
canonical JSON checksum of payload, `sha256:<hex>`. Intent payload is exactly `{request_id,card_digest,input_digest,card,plan}`;
record payload is exactly `{card,result}`. Validate schema, fields, checksums, ID/directory, plan and cross-file identities.
Maximum envelope size is 4194304 bytes and container depth 40; inner card/runtime limits are unchanged.
Outputs themselves can contain sensitive data. This explicitly authorized local plaintext store is not encryption/secret scanning;
checksums detect inconsistency, not an attacker able to rewrite content and checksums together.

Only publish after execution and bounded direct-child cleanup attempts. Unconfirmed cleanup retains cleanup_unconfirmed and cannot
succeed. Write/flush/sync a temporary file, then atomically commit without replacement in the same directory.
A shared atomic CommitFence orders cancellation against the commit claim. Cancellation winning prevents success publication;
a commit winning is awaited within the remaining budget, with unresolved IO reported unknown/cleanup_unconfirmed rather than a conflicting failure.
Temporary files are never terminal success or automatically promoted. Oversize results remove outputs and attempt a smaller
failed/run.storage record retaining identity, steps and completed artifacts. Publication failure retains intent and known facts,
returns run.storage without outputs/record_path, and never silently falls back to memory success.
Valid intent without terminal reopens as unknown/run.interrupted, every fixed-plan step unknown; it is never resumed or redispatched.
No arbitrary-power-loss, disk-rollback or malicious-local-edit exactly-once guarantee is made.

## Files

Only durable mode interprets optional `relay_artifacts:[{path,media_type}]` in the complete structuredContent object.
Entries have exactly those fields. Each path is relative to that role's startup-authorized artifacts_root, an existing absolute
directory disjoint from cards-root/runs-root; roles may share it. Requests/cards/tool replies cannot supply root authority.
A manifest without root authorization fails. Text is not JSON-parsed and the tool's complete adapted value is not projected/changed.

Maximum 16 files/run, 16777216 bytes/file, 67108864 bytes/run, counted from actual reads rather than trusting metadata.
media_type is a 1..127-byte ASCII single type/subtype token without parameters/control characters, a declaration not content detection.
Use retained capability directories and the same opened regular-file handle for read/count/hash/copy. Reject absolute/drive/UNC/parent/
URL/device paths and escaping links, directories and non-regular files. No canonicalize-then-ambient-open race.
Safely resolved in-root relative links may work; universal symlink support is not promised. Generated destinations never overwrite.
Source files may change: only copied bytes and their checksum are promised, not an atomic snapshot of an uncooperative source.

Import follows complete value/schema validation and precedes step success and all downstream calls. Stop on failure without rolling
back external effects. Preserve previously completed imports, including those before a later bad item; never list partial temp files.
Results add `artifacts:[{step_id,path,bytes,media_type,digest}]`; paths are relative to record.json. Committed terminal record_path is
relative to runs-root. No artifacts means an empty array.

## Readback

`relay_run_read({request_id})` needs no bindings. Missing/non-string/invalid IDs or extra fields yield -32602.
Verified reads return `{record:<envelope>,integrity:"verified",record_path:<root-relative-path>}`, after verifying intent identity,
record checksum and each artifact's relative path, regular-file status, actual size and SHA256.
An active local owner returns its running snapshot with integrity="running", without record_path.
Reopened pending intent returns a virtual envelope and integrity="interrupted", with unknown/run.interrupted result.
These reads have isError=false for successful readback, not successful execution. One text JSON equals structuredContent.
Missing IDs return `{valid:false,error:{code:"record.not_found",path,message}}`; bad records/artifacts return fixed sanitized
record.integrity with isError=true, never partial trusted outputs. Same-ID relay_run replay also checks disk, returning
rejected/run.integrity on corruption without any new external startup/call.
No editing, deletion, directory listing or network artifact-download API is provided. See [runtime lifecycle](run.md) for bounded IO.
