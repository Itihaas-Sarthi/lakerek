// F5 on a .lak file: runs it and stops at your breakpoints. No launch.json needed.
const vscode = require('vscode');
const path = require('path');

function debugging(exe) {
  const now = () => { const ed = vscode.window.activeTextEditor; return ed && ed.document.languageId === 'lakerek' ? ed.document : null; };
  return [
    vscode.debug.registerDebugAdapterDescriptorFactory('lakerek', { createDebugAdapterDescriptor: () => new vscode.DebugAdapterExecutable(exe(), ['debugger']) }),
    vscode.debug.registerDebugConfigurationProvider('lakerek', {
      provideDebugConfigurations: () => [{ type: 'lakerek', request: 'launch', name: 'Run this Lakerek program', program: '${file}' }],
      resolveDebugConfiguration(folder, c) {
        const doc = now();
        if (!c.program) {
          if (!doc) {
            vscode.window.showInformationMessage('Open a .lak file first, then press F5.');
            return undefined;
          }
          c = { ...c, type: 'lakerek', request: 'launch', name: c.name || 'Run this Lakerek program', program: doc.fileName };
        }
        // it runs in the terminal, so you can type answers there
        return { console: 'integratedTerminal', ...(folder || doc ? { cwd: folder ? folder.uri.fsPath : path.dirname(doc.fileName) } : {}), ...c };
      },
    }),
    vscode.commands.registerCommand('lakerek.debug', async () => {
      const doc = now();
      if (!doc) return;
      await doc.save();
      const folder = vscode.workspace.getWorkspaceFolder(doc.uri);
      // your own way of starting it, from launch.json, comes first
      const own = vscode.workspace.getConfiguration('launch', folder).get('configurations') || [];
      if (own.some(c => c && c.type === 'lakerek')) return vscode.commands.executeCommand('workbench.action.debug.start');
      return vscode.debug.startDebugging(folder, { type: 'lakerek', request: 'launch', name: 'Run this Lakerek program', program: doc.fileName });
    }),
  ];
}
module.exports = { debugging };
