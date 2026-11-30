# Connect to Monica KMP

Open the desired KeePass database or Bitwarden account in the desktop app. Go directly to **Settings → Security → Monica CLI / MCP**; the local Monica vault is also available there. Select one source. A grant lasts 10 minutes or 128 authenticated requests and is invalid after locking, reopening or switching the source, revoking, or replacing the grant.

| Command after `monica-pass desktop --client <session-file>` | Result |
| --- | --- |
| `sources` | The source and access level approved for this file. |
| `search [words] [--offset N]` | Up to 25 eligible login titles. Pass back `nextOffset` to see more. |
| `open <handle>` | Opens the matching record in Monica's normal detail view. |
| `rename <handle> <new-title>` | Renames the selected login through its source. |
| `mcp` | Serves the read-only title search tool over stdio. Management grants cannot start this server. |

Only a management search returns action handles. Handles are single-use and bound to the reviewed record and revision. Search again after using a handle, a conflict or a refresh. After a timeout during a write, check the source in Monica before retrying. Open the item in Monica to edit other fields. Read-only grants allow title discovery, not opening, renaming or revealing credentials. Information stored in titles is visible to that client.

As of CLI 1.0.102, `desktop sources` reports the authenticated `protocol.version` and the operations the grant allows. With the original desktop bridge it reports `capabilitiesAdvertised: false`; existing v1 operations continue to work. A future descriptor reports `desktop_protocol_mismatch` before connecting. An unreadable Windows grant reports `desktop_grant_unavailable`: open Monica under the intended OS account and issue a new grant once system key storage is working. Neither requires resetting a vault. [Wire contract and compatibility](desktop-protocol.md).

Use `--json` before `desktop` for structured CLI responses. MCP clients use the command and arguments copied from the read-only grant in Settings. Use only the file path in that configuration. The app does not listen until granted. Vault keys, passwords and upstream tokens stay in KMP. Loopback messages authenticate both ends with fresh nonces; the temporary grant is sealed for the Windows user or created with mode 0600 on Unix. This trusts the local OS and programs with access to the grant. The separate MDBX gateway and repository Issue MCP retain their original commands.
