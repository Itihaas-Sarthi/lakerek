// A tiny stand-in for the real `express`, with only what notes_api.js uses, so the test needs nothing from the internet
const http = require('http');
const express = () => {
  const routes = [];
  const app = { use() {}, listen(port, done) { http.createServer((req, res) => answer(req, res)).listen(Number(port), '127.0.0.1', done); } };
  for (const m of ['get', 'post', 'put', 'delete']) app[m] = (path, go) => routes.push([m.toUpperCase(), path.split('/'), go]);
  const answer = (req, res) => {
    let sent = '';
    req.on('data', (d) => (sent += d));
    req.on('end', () => {
      const url = new URL(req.url, 'http://x');
      req.query = Object.fromEntries(url.searchParams);
      req.body = sent ? JSON.parse(sent) : {};
      res.status = (n) => { res.statusCode = n; return res; };
      res.json = (x) => { res.setHeader('content-type', 'application/json'); res.end(JSON.stringify(x)); };
      res.send = (x) => (typeof x === 'string' ? res.end(x) : res.json(x));
      const parts = url.pathname.split('/');
      for (const [m, path, go] of routes) {
        if (m !== req.method || path.length !== parts.length || !path.every((p, i) => p[0] === ':' || p === parts[i])) continue;
        req.params = {};
        path.forEach((p, i) => { if (p[0] === ':') req.params[p.slice(1)] = decodeURIComponent(parts[i]); });
        return go(req, res);
      }
      res.status(404).json({ error: 'nothing here' });
    });
  };
  return app;
};
express.json = () => {};
module.exports = express;
