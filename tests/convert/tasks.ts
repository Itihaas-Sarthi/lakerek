// a task list in TypeScript
interface Task {
  id: number;
  title: string;
  done: boolean;
  tags: string[];
}

type Filter = 'all' | 'open' | 'done';

class TaskList {
  private tasks: Task[] = [];
  private nextId: number = 1;

  add(title: string, tags: string[] = []): Task {
    const task: Task = { id: this.nextId, title, done: false, tags };
    this.nextId += 1;
    this.tasks.push(task);
    return task;
  }

  finish(id: number): boolean {
    for (const task of this.tasks) {
      if (task.id === id) {
        task.done = true;
        return true;
      }
    }
    return false;
  }

  list(filter: Filter = 'all'): Task[] {
    switch (filter) {
      case 'open':
        return this.tasks.filter((t) => !t.done);
      case 'done':
        return this.tasks.filter((t) => t.done);
      default:
        return this.tasks;
    }
  }

  tagCounts(): Map<string, number> {
    const counts = new Map<string, number>();
    for (const task of this.tasks) {
      for (const tag of task.tags) {
        counts.set(tag, (counts.get(tag) ?? 0) + 1);
      }
    }
    return counts;
  }
}

function show(tasks: Task[]): void {
  if (tasks.length === 0) {
    console.log('  nothing');
    return;
  }
  for (const { id, title, done } of tasks) {
    console.log(`  ${done ? '[x]' : '[ ]'} ${id} ${title}`);
  }
}

const list = new TaskList();
list.add('Write the report', ['work']);
list.add('Buy flour', ['home', 'shop']);
list.add('Fix the bike', ['home']);
console.log(list.finish(2), list.finish(9));

console.log('All:');
show(list.list());
console.log('Open:');
show(list.list('open'));
console.log('Done:');
show(list.list('done'));

const counts = list.tagCounts();
for (const [tag, n] of counts) {
  console.log(`${tag}: ${n}`);
}
const longest: string = list
  .list()
  .map((t) => t.title)
  .reduce((a, b) => (b.length > a.length ? b : a), '');
console.log(`Longest title: ${longest} (${longest.length})`);

function average(numbers: number[]): number {
  return numbers.reduce((a, b) => a + b, 0) / numbers.length;
}
console.log(average([4, 8, 15, 16, 23, 42]).toFixed(3));

function safeDivide(a: number, b: number): number {
  if (b === 0) {
    throw new Error('b is 0');
  }
  return a / b;
}
try {
  console.log(safeDivide(9, 3));
  console.log(safeDivide(1, 0));
} catch (e) {
  console.log('Problem: ' + e.message);
}
