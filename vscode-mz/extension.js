// Extensão MZ para VS Code: executar, compilar e mostrar erros.
const vscode = require('vscode');
const { execFile } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

let diagnosticos;
let avisouFalta = false;

function caminhoMz() {
  const cfg = vscode.workspace.getConfiguration('mz').get('caminho');
  if (cfg) return cfg;
  const exe = process.platform === 'win32' ? 'mz.exe' : 'mz';
  const instalado = path.join(os.homedir(), '.mz', 'bin', exe);
  return fs.existsSync(instalado) ? instalado : 'mz';
}

/** Pasta com mz.toml acima do ficheiro, ou null. */
function encontrarProjeto(ficheiro) {
  let dir = path.dirname(ficheiro);
  for (;;) {
    if (fs.existsSync(path.join(dir, 'mz.toml'))) return dir;
    const pai = path.dirname(dir);
    if (pai === dir) return null;
    dir = pai;
  }
}

function terminal() {
  let t = vscode.window.terminals.find((x) => x.name === 'MZ');
  if (!t) {
    const opts = { name: 'MZ' };
    if (process.platform === 'win32') opts.shellPath = 'powershell.exe';
    t = vscode.window.createTerminal(opts);
  }
  return t;
}

function q(s) {
  return process.platform === 'win32' ? `'${s.replace(/'/g, "''")}'` : `'${s.replace(/'/g, "'\\''")}'`;
}

async function documentoAtual(uri) {
  if (uri && uri.fsPath) return vscode.workspace.openTextDocument(uri);
  const ed = vscode.window.activeTextEditor;
  return ed ? ed.document : undefined;
}

/** modo: 'vm' | 'nativo' | 'build' */
async function correr(modo, uri) {
  const doc = await documentoAtual(uri);
  if (!doc || doc.languageId !== 'mz') {
    vscode.window.showWarningMessage('Abra um ficheiro .mz primeiro.');
    return;
  }
  await doc.save();
  const mz = q(caminhoMz());
  const amp = process.platform === 'win32' ? '& ' : '';
  const projeto = encontrarProjeto(doc.fileName);
  const usaExtern = /^\s*(extern|externo)\s+fn\b/m.test(doc.getText());
  let cmd;
  if (projeto && modo !== 'vm') {
    cmd = `cd ${q(projeto)}; ${amp}${mz} ${modo === 'build' ? 'build' : 'run'}`;
  } else if (modo === 'build') {
    cmd = `${amp}${mz} build ${q(doc.fileName)} --nativo`;
  } else if (modo === 'nativo' || usaExtern) {
    cmd = projeto ? `cd ${q(projeto)}; ${amp}${mz} run` : `${amp}${mz} run ${q(doc.fileName)} --nativo`;
  } else {
    cmd = `${amp}${mz} run ${q(doc.fileName)}`;
  }
  const t = terminal();
  t.show(true);
  t.sendText(cmd);
}

function verificar(doc) {
  if (doc.languageId !== 'mz' || doc.uri.scheme !== 'file') return;
  if (!vscode.workspace.getConfiguration('mz').get('verificarAoGuardar')) return;
  execFile(caminhoMz(), ['check', doc.fileName], { timeout: 10000 }, (err, _out, stderr) => {
    if (err && err.code === 'ENOENT') {
      if (!avisouFalta) {
        avisouFalta = true;
        vscode.window.showWarningMessage('MZ: o programa "mz" não foi encontrado. Instale o SDK (install.ps1) ou configure "mz.caminho".');
      }
      return;
    }
    const m = /^erro: (.*)\r?\n\s+--> .*:(\d+)/m.exec(stderr || '');
    if (!m) {
      diagnosticos.set(doc.uri, []);
      return;
    }
    const linha = Math.max(0, Math.min(parseInt(m[2], 10) - 1, doc.lineCount - 1));
    const texto = doc.lineAt(linha);
    const range = new vscode.Range(linha, texto.firstNonWhitespaceCharacterIndex, linha, texto.text.length);
    const d = new vscode.Diagnostic(range, m[1], vscode.DiagnosticSeverity.Error);
    d.source = 'mz';
    diagnosticos.set(doc.uri, [d]);
  });
}

async function verRust(uri) {
  const doc = await documentoAtual(uri);
  if (!doc) return;
  await doc.save();
  execFile(caminhoMz(), ['rust', doc.fileName], { maxBuffer: 16 << 20 }, async (err, out, stderr) => {
    if (err && !out) {
      vscode.window.showErrorMessage('MZ: ' + (stderr || err.message).split('\n')[0]);
      return;
    }
    const d = await vscode.workspace.openTextDocument({ language: 'rust', content: out });
    vscode.window.showTextDocument(d, vscode.ViewColumn.Beside);
  });
}

async function novoProjeto() {
  const nome = await vscode.window.showInputBox({ prompt: 'Nome do projeto MZ', value: 'meu_projeto' });
  if (!nome) return;
  const pasta = await vscode.window.showOpenDialog({ canSelectFolders: true, canSelectFiles: false, openLabel: 'Criar aqui' });
  if (!pasta || !pasta[0]) return;
  execFile(caminhoMz(), ['new', nome], { cwd: pasta[0].fsPath }, (err, _out, stderr) => {
    if (err) {
      vscode.window.showErrorMessage('MZ: ' + (stderr || err.message));
      return;
    }
    const dir = vscode.Uri.file(path.join(pasta[0].fsPath, nome));
    vscode.commands.executeCommand('vscode.openFolder', dir, { forceNewWindow: false });
  });
}

function activate(ctx) {
  diagnosticos = vscode.languages.createDiagnosticCollection('mz');
  ctx.subscriptions.push(
    diagnosticos,
    vscode.commands.registerCommand('mz.executar', (u) => correr('vm', u)),
    vscode.commands.registerCommand('mz.executarNativo', (u) => correr('nativo', u)),
    vscode.commands.registerCommand('mz.compilar', (u) => correr('build', u)),
    vscode.commands.registerCommand('mz.verRust', verRust),
    vscode.commands.registerCommand('mz.novoProjeto', novoProjeto),
    vscode.workspace.onDidOpenTextDocument(verificar),
    vscode.workspace.onDidSaveTextDocument(verificar),
    vscode.workspace.onDidCloseTextDocument((d) => diagnosticos.delete(d.uri))
  );
  vscode.workspace.textDocuments.forEach(verificar);
}

function deactivate() {}

module.exports = { activate, deactivate };
