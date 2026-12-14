# Editor Diagnostics (LSP Server)

`codeint lsp` runs a local Language Server Protocol (LSP) server over standard input and standard output.
It opens no network port and reuses the in-memory lowering cache across file saves.
See [codeint lsp](../reference.md#codeint-lsp) for the CLI contract and [Inline suppressions](../reference.md#inline-suppressions) for suppression comment syntax.

## Capabilities

- **Diagnostics**: publishes Findings for open files on open and save, and clears them when a file closes.
- **Hover**: explains the Metric and links the matching section of `docs/reference.md`.
- **Code actions**: offers a `quickfix` action that inserts an inline suppression comment (`codeint-ignore-next-line` or `codeint-ignore-file`) using the file language's comment syntax.

When `suppressions.require_reason` is `true` in the configuration file, the quickfix appends `-- reason` so the suppression is valid on save.

## Neovim

Configure `codeint lsp` with Neovim's built-in LSP client (`vim.lsp.config` in Neovim 0.11+):

```lua
vim.lsp.config("codeint", {
  cmd = { "codeint", "lsp" },
  root_markers = { ".git", "codeint.json", "codeint.jsonc", "codeint.toml", "codeint.yaml" },
  filetypes = {
    "typescript",
    "typescriptreact",
    "javascript",
    "javascriptreact",
    "vue",
    "svelte",
    "astro",
    "rust",
    "php",
    "dart",
    "python",
    "go",
    "sql",
    "sh",
    "bash",
    "zsh",
    "cs",
  },
})

vim.lsp.enable("codeint")
```

## Zed

Register `codeint lsp` as a language server in `~/.config/zed/settings.json` (or `.zed/settings.json`):

```json
{
  "lsp": {
    "codeint": {
      "binary": {
        "path": "codeint",
        "arguments": ["lsp"]
      }
    }
  },
  "languages": {
    "TypeScript": {
      "language_servers": ["codeint", "..."]
    },
    "Rust": {
      "language_servers": ["codeint", "..."]
    },
    "Python": {
      "language_servers": ["codeint", "..."]
    },
    "Go": {
      "language_servers": ["codeint", "..."]
    },
    "SQL": {
      "language_servers": ["codeint", "..."]
    }
  }
}
```

Add the `"codeint"` entry to any other supported language in `"languages"` where you want live diagnostics.

## VS Code

VS Code connects to stdio LSP servers through a generic LSP client extension or a workspace extension using `vscode-languageclient`.
Configure the server command as `codeint` with arguments `["lsp"]` and stdio transport:

```json
{
  "command": "codeint",
  "args": ["lsp"],
  "transport": "stdio"
}
```

In a `vscode-languageclient` extension, pass `{ command: "codeint", args: ["lsp"] }` as `ServerOptions` and match the workspace files in `DocumentSelector`.
