// Before building the installer, assembles res/parser: its own node.exe, the demo parsing scripts
// and demoparser2 with its native Windows module. installer/release.cjs puts the folder next to the exe,
// so an installed FragLight needs neither Node.js nor the project sources.
const fs = require("fs");
const path = require("path");

const root = path.join(__dirname, "..");
const out = path.join(root, "res", "parser");

fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(path.join(out, "scripts"), { recursive: true });

// Node, которым запущен этот скрипт, и становится Node программы
fs.copyFileSync(process.execPath, path.join(out, "node.exe"));

for (const f of fs.readdirSync(path.join(root, "scripts"))) {
  if (f.endsWith(".cjs") && f !== "bundle-parser.cjs") {
    fs.copyFileSync(path.join(root, "scripts", f), path.join(out, "scripts", f));
  }
}

// только то, что нужно для require("@laihoe/demoparser2") на Windows x64
const pkgs = {
  "@laihoe/demoparser2": ["index.js", "package.json"],
  "@laihoe/demoparser2-win32-x64-msvc": ["demoparser2.win32-x64-msvc.node", "package.json"],
};
for (const [pkg, files] of Object.entries(pkgs)) {
  const from = path.join(root, "node_modules", pkg);
  const to = path.join(out, "node_modules", pkg);
  fs.mkdirSync(to, { recursive: true });
  for (const f of files) fs.copyFileSync(path.join(from, f), path.join(to, f));
}

const size = (dir) => fs.readdirSync(dir, { withFileTypes: true })
  .reduce((s, e) => s + (e.isDirectory() ? size(path.join(dir, e.name)) : fs.statSync(path.join(dir, e.name)).size), 0);
console.log(`parser bundle: ${(size(out) / 1e6).toFixed(1)} MB (node ${process.version})`);
