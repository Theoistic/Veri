// Run via VS Code's --extensionTestsPath in an isolated fixture workspace.
const vscode = require("vscode");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const pause = () => new Promise(resolve=>setTimeout(resolve,100));

exports.run = async () => {
  const folder = vscode.workspace.workspaceFolders[0].uri.fsPath;
  const log = path.join(folder,"report.txt");
  try {
    const file = path.join(folder,"sample.veri");
    assert.equal(fs.readFileSync(file,"utf8").trim(),"answer 1","Use a new test fixture");
    const doc = await vscode.workspace.openTextDocument(file);
    const editor = await vscode.window.showTextDocument(doc);
    assert.equal(doc.languageId,"veri");
    await vscode.extensions.getExtension("veri.veri").activate();
    async function save(source) {
      assert.ok(await editor.edit(builder=>builder.replace(
        new vscode.Range(doc.positionAt(0),doc.positionAt(doc.getText().length)),source)));
      await vscode.commands.executeCommand("workbench.action.files.save");
      assert.ok(!doc.isDirty);
    }
    async function diagnostics(n) {
      for (let i=0;i<100;i++) {
        const items = vscode.languages.getDiagnostics(doc.uri);
        if (items.length === n) return items;
        await pause();
      }
      throw Error("Expected "+n+" diagnostics");
    }
    // The workbench installs its save participants after startup.
    await new Promise(resolve=>setTimeout(resolve,4500));
    assert.ok(await editor.edit(b=>b.insert(doc.positionAt(7)," ")));
    const provider = await vscode.commands.executeCommand("vscode.executeFormatDocumentProvider",doc.uri,
      {tabSize:2,insertSpaces:true});
    assert.ok(provider?.length,"Formatter unavailable at "+vscode.workspace.getConfiguration("veri").get("path"));
    assert.ok(vscode.workspace.getConfiguration("editor",doc).get("formatOnSave"));
    await save("answer  2+3");
    assert.equal(doc.getText().trim(),"answer 2 + 3");
    await save("answer absent");
    const [problem] = await diagnostics(1);
    assert.match(problem.message,/unknown name/i);
    assert.equal(doc.getText(problem.range),"absent");
    await save("answer  7*6");
    await diagnostics(0);
    assert.equal(doc.getText().trim(),"answer 7 * 6");
    await vscode.commands.executeCommand("veri.runFile");
    fs.writeFileSync(log,"Passed activation, save formatting, diagnostic span, clearing and run command");
  } catch (error) {
    fs.writeFileSync(log,error.stack);
    throw error;
  }
};
