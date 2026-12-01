# Print quotation: handwritten R2A directory package

`quote_print` computes setup + copies × per-copy price from independent `data/rates.json`.
These are illustrative prices, not a live commercial offer. No network, AI model or installer is involved.
The 37-line Python server uses the official **mcp SDK 1.28.1**, tested with **Python 3.12.10**;
Python and that SDK must already exist on the destination machine. They are not shipped in this package.
Other versions/platforms are not certified; prepare checks program existence, not SDK installation/version.

Copy this entire directory to a location of your choice (the outer directory may have Chinese/spaces).
Use `cartridgeflow-relay package inspect <package-root>`, review its digest and dependency/role requests,
then `cartridgeflow-relay package prepare <package-root> --digest <digest> --local <absolute-local-json> --out <absolute-new-directory>`.
Build private local.json outside the package using the [placeholder-only contract example](../../../schema/package.md).
Map `python` to an existing absolute Python executable; grant `printer` only `quote_print`, with no pass_env.
Do not distribute local.json or prepared absolute machine paths. Inspect/prepare never starts the server.

Launch the existing author/runtime desktops with the generated `author.json` / `runtime.json`.
For `stock=flyer`, `quantity=100` gives **1450 cents USD**, and `quantity=200` gives **2650 cents USD**.
`stock=poster`, `quantity=100` gives **9000 cents USD**. Changing the asset changes quotations and the package digest.
The program resolves its asset relative to `__file__`, not the host working directory.
Only the four selected scalar output leaves are published. Use distinct authorized run IDs for new inputs;
read back actual durable records, not just these expected numbers. This README does not claim desktop/AI acceptance.

## External-only variation (operator-created, not a second bundled example)

Keep server.py and data/rates.json together in a separate existing directory. In a copy of the manifest,
remove both from files, replace dependencies with a `quote_service` preparation note, change the printer
source to `{"dependency":"quote_service"}` and args to `[]`. In private local.json map quote_service.command
to absolute Python and args to `["-B", "<ABSOLUTE_EXTERNAL_SERVER_PY>"]`; grants stay unchanged.
Do not leave those files in the distribution. Re-inspect and use the new digest: absent mapping must fail;
with explicit mapping the external service can run without being copied into payload. No automatic installation.

A digest is not a signature, encryption, OS sandbox or runtime code hash protection. The MCP program has
local account privileges; review it before granting execution. This hand-authored business example does not
complete old T05 or R2B real external-AI authoring acceptance, and does not cancel future AI/default-manager intent.
