// Starts a server, asks it everything in the list, and writes the answers:   node ask.mjs port which command...
import { spawn } from 'child_process';
const [port, which, ...command] = process.argv.slice(2);
const asks = {
  notes: ['GET /health', 'GET /hello', 'GET /hello?name=Zo%C3%AB', 'GET /notes', 'GET /notes?q=MIA', 'GET /notes/2', 'GET /notes/9', 'POST /notes {"title":"Fix the bike"}', 'POST /notes {}', 'PUT /notes/1 {"done":true}', 'PUT /notes/7 {"done":true}', 'DELETE /notes/2', 'GET /notes', 'GET /nowhere'],
  bills: ['GET /', 'GET /bills', 'GET /bills?customer=Ben', 'GET /bills/1', 'GET /bills/5', 'POST /bills {"customer":"Mia","total":12.25}', 'POST /bills {"total":3}', 'POST /bills {"customer":"Mia","total":-1}', 'GET /bills/3', 'GET /total', 'GET /total?limit=50'],
}[which];
const server = spawn(command[0], command.slice(1), { stdio: 'ignore' });
let gone = false;
server.on('exit', () => (gone = true));
const at = `http://127.0.0.1:${port}`;
for (let i = 0; i < 300 && !gone; i++) { try { await fetch(at + '/'); break; } catch { await new Promise((r) => setTimeout(r, 100)); } }
for (const a of asks) {
  const [, how, path, body] = a.match(/^(\S+) (\S+) ?(.*)$/);
  try {
    const r = await fetch(at + path, { method: how, body: body || undefined, headers: body ? { 'content-type': 'application/json' } : {} });
    let text = await r.text();
    try { text = JSON.stringify(JSON.parse(text)); } catch {}
    // two things are different on purpose, and the converter says so: 201 is 200, and a refusal is called "problem"
    if (r.status >= 400) text = r.status === 404 && path === '/nowhere' ? '' : text.replace('{"error":', '{"problem":');
    console.log(a, '->', r.status === 201 ? 200 : r.status, text.replace(/(\d)\.0\b/g, '$1'));
  } catch (e) { console.log(a, '-> no answer'); }
}
server.kill();
