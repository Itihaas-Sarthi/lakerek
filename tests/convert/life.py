# Conway's game of life on a small grid
ROWS = 8
COLS = 10


def make_grid():
    return [[0 for _ in range(COLS)] for _ in range(ROWS)]


def place(grid, row, col):
    glider = [(0, 1), (1, 2), (2, 0), (2, 1), (2, 2)]
    for dr, dc in glider:
        grid[row + dr][col + dc] = 1


def neighbours(grid, row, col):
    count = 0
    for dr in [-1, 0, 1]:
        for dc in [-1, 0, 1]:
            if dr == 0 and dc == 0:
                continue
            r = (row + dr) % ROWS
            c = (col + dc) % COLS
            count += grid[r][c]
    return count


def step(grid):
    new = make_grid()
    for row in range(ROWS):
        for col in range(COLS):
            n = neighbours(grid, row, col)
            if grid[row][col] == 1 and n in (2, 3):
                new[row][col] = 1
            elif grid[row][col] == 0 and n == 3:
                new[row][col] = 1
    return new


def show(grid):
    for row in grid:
        print("".join("#" if cell else "." for cell in row))


def alive(grid):
    return sum(sum(row) for row in grid)


grid = make_grid()
place(grid, 1, 1)
for generation in range(4):
    print(f"Generation {generation}, {alive(grid)} alive")
    show(grid)
    grid = step(grid)
print("Done after", generation + 1)
