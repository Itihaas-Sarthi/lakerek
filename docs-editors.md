# Lakerek in your code editor

Lakerek has two helpers inside it. Your editor starts them by itself, so you never type these commands:

- `lakerek editor` shows mistakes while you type, suggests words, says what a word is, jumps to where something is made, finds every use, renames, tidies, and fixes mistakes for you.
- `lakerek debugger` runs your program and stops at the lines you pick, so you can look at every variable.

Everything happens on your computer. Nothing is sent anywhere.

In every example below, `lakerek` works if your computer can find Lakerek by its name. If it can't, write its full place, like `C:/lakerek/lakerek.exe`.

## VS Code, Cursor and Antigravity

1. Open the Extensions panel, click `...` at the top, pick **Install from VSIX**, and choose `vscode/lakerek.vsix`.
2. Open Settings, look for `lakerek.path`, and write where Lakerek is.
3. Open a `.lak` file.

What you can do:

| Key | What it does |
|---|---|
| F5 | Runs the program and stops at your breakpoints |
| Ctrl+F5, or the play button | Runs it without stopping |
| F9, or a click left of a line number | Puts a breakpoint on a line |
| F10, F11, Shift+F11 | Next line, into a function, out of a function |
| F12 | Goes to where a word is made |
| Shift+F12 | Shows every place it's used |
| F2 | Renames it everywhere |
| Ctrl+. | Fixes a mistake for you |
| Shift+Alt+F | Tidies the file |

Right-click a breakpoint to give it a condition, like `score > 10`, or a message to print, like `the score is {score}`.

You don't need a `launch.json`. If you want one, this is all of it:

```json
{
  "configurations": [
    {
      "type": "lakerek",
      "request": "launch",
      "name": "Run my game",
      "program": "${workspaceFolder}/game.lak",
      "args": ["easy"],
      "stopOnEntry": false,
      "console": "integratedTerminal"
    }
  ]
}
```

`console` says where the program prints and asks: `integratedTerminal` or `internalConsole` (the debug console; type answers on its last line).

## Neovim (0.11 or newer)

Put this in `init.lua`:

```lua
vim.filetype.add({ extension = { lak = 'lakerek' } })
vim.lsp.config('lakerek', { cmd = { 'lakerek', 'editor' }, filetypes = { 'lakerek' }, root_markers = { '.git' } })
vim.lsp.enable('lakerek')
```

The colours come from Lakerek too. For breakpoints, with the `nvim-dap` plugin:

```lua
local dap = require('dap')
dap.adapters.lakerek = { type = 'executable', command = 'lakerek', args = { 'debugger' } }
dap.configurations.lakerek = {
  { type = 'lakerek', request = 'launch', name = 'Run this file', program = '${file}' },
}
```

When the program asks something, type the answer in the `dap` REPL.

## Helix

Put this in `languages.toml`:

```toml
[language-server.lakerek]
command = "lakerek"
args = ["editor"]

[[language]]
name = "lakerek"
scope = "source.lakerek"
file-types = ["lak"]
comment-token = "#"
indent = { tab-width = 2, unit = "  " }
language-servers = ["lakerek"]

[language.debugger]
name = "lakerek"
transport = "stdio"
command = "lakerek"
args = ["debugger"]

[[language.debugger.templates]]
name = "run"
request = "launch"
completion = [{ name = "program", completion = "filename" }]
args = { program = "{0}" }
```

Helix has no colours for Lakerek yet.

## JetBrains (IntelliJ, PyCharm, WebStorm, RustRover...)

1. Install the free plugin **LSP4IJ**.
2. Settings, **Languages & Frameworks**, **Language Servers**, `+`. Name: `Lakerek`. Command: `lakerek editor`. In **Mappings**, **File name patterns**, add `*.lak` with the language id `lakerek`.
3. For colours: Settings, **Editor**, **TextMate Bundles**, `+`, and pick the `vscode` folder that comes with Lakerek.
4. For breakpoints: **Run**, **Edit Configurations**, `+`, **Debug Adapter Protocol**. Command: `lakerek debugger`. Launch settings: `{ "request": "launch", "program": "$FilePath$" }`

## Zed

Zed only learns a new language from an extension made for Zed, and there isn't one for Lakerek yet. Until then you can run the open file from Zed. Put this in `.zed/tasks.json`:

```json
[
  { "label": "Run this Lakerek file", "command": "lakerek", "args": ["run", "$ZED_FILE"] },
  { "label": "Check this Lakerek file", "command": "lakerek", "args": ["check", "$ZED_FILE"] }
]
```

If you make a Zed extension, its language server is `lakerek editor` and its debug adapter is `lakerek debugger`.

## Any other editor

If it speaks LSP, the command is `lakerek editor`. If it speaks DAP, the command is `lakerek debugger`, with a `launch` request that has `program` in it. Both talk over the standard input and output.

## Good to know

- A program with a page runs in the browser, so breakpoints don't stop it. Put `pause` on a line instead.
- A file that only works as a part of a bigger program can show mistakes when you open it on its own, because the names it uses are made in the other file.
- The first F5 after a change takes a few seconds, because the program is made into machine code first.
