// a small API for notes, the way Express programs look
const express = require('express');
const app = express();
const PORT = process.env.NOTES_PORT || 4951;

app.use(express.json());

let notes = [
  { id: 1, title: 'Buy flour', done: false },
  { id: 2, title: 'Call Mia', done: true },
];
let nextId = 3;

// says that the server is there
app.get('/health', (req, res) => {
  res.json({ ok: true });
});

app.get('/hello', (req, res) => {
  const name = req.query.name || 'you';
  res.send(`Hello ${name}!`);
});

// all notes, or only the ones with this word in them
app.get('/notes', (req, res) => {
  const q = req.query.q;
  if (q) {
    return res.json(notes.filter((n) => n.title.toLowerCase().includes(q.toLowerCase())));
  }
  res.json(notes);
});

app.get('/notes/:id', (req, res) => {
  const note = notes.find((n) => n.id === Number(req.params.id));
  if (!note) return res.status(404).json({ error: 'No such note' });
  res.json(note);
});

app.post('/notes', (req, res) => {
  const { title } = req.body;
  if (!title) {
    res.status(400).json({ error: 'title is needed' });
    return;
  }
  const note = { id: nextId++, title, done: false };
  notes.push(note);
  res.status(201).json(note);
});

app.put('/notes/:id', (req, res) => {
  const id = parseInt(req.params.id, 10);
  const { done } = req.body;
  if (typeof done !== 'boolean') {
    return res.status(400).json({ error: 'done has to be true or false' });
  }
  for (const note of notes) {
    if (note.id === id) {
      note.done = done;
      return res.json(note);
    }
  }
  res.status(404).json({ error: `There is no note ${id}` });
});

app.delete('/notes/:id', (req, res) => {
  const id = Number(req.params.id);
  notes = notes.filter((n) => n.id !== id);
  res.json({ left: notes.length });
});

app.listen(PORT, () => console.log(`Notes are on http://localhost:${PORT}`));
