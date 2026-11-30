# Desktop bridge protocol v1

The descriptor version selects the frame contract. It has no vault key. Unknown descriptor versions must be rejected before opening a socket. The Windows descriptor is protected for the current user by DPAPI; Unix descriptors must be private. A failed OS unseal is a grant error, not a vault authentication result.

Each connection exchanges one request on IPv4 loopback. The client sends 32 random bytes; the server sends its own 32 random bytes and HMAC-SHA256(key, "server" || clientNonce || serverNonce). After verification the client sends a four-byte big-endian length and UTF-8 JSON body (1–4096 bytes), then HMAC-SHA256 over "request", the same nonces and body. The server authenticates before dispatch and returns the same length/body/MAC layout with "reply" (up to 65536 bytes). Never retry an unconfirmed write automatically.

| Grant | Supported operations |
| --- | --- |
| Read | `sources`, `search`, `catalog`, `catalogSearch`. The stdio MCP exports only title search. |
| Management | `sources`, `search`, `open`, `rename`. A selected handle is single-use and revision-bound. |

A successful `sources` response includes `source`, `access`, and, on updated servers, `protocol: {version: 1, capabilitiesAdvertised: true, operations: [...]}`. This additive field can be ignored by older v1 clients. CLI 1.0.102 normalizes an old server's missing field to `{version: 1, capabilitiesAdvertised: false}` and does not invent additional capabilities. An actual incompatible frame or descriptor change needs a new protocol number. Application versions and protocol versions are independent. Pair an older standalone release with its documented tools; releases before the desktop subcommand must use the executable bundled with KMP.
