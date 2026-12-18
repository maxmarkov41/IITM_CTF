# Maze Puzzle — Shaastra CTF

**Category:** Misc  
**Challenge:** Maze Puzzle  
**Service:** `34.100.195.217:5002`  
**Flag:** `Shaastra{y0u_3sc4p3d_th3_gl4d3_n0w_run_m4z3_runn3r}`

## 1. Challenge overview

The challenge provided an interactive TCP service rather than a downloadable executable or a maze map. After connecting, the service presented a text prompt and accepted one movement command at a time:

- `w` — move up
- `s` — move down
- `a` — move left
- `d` — move right

The objective was to navigate from the starting cell to the exit. The server's responses were the only source of information about the maze, so the solution required exploring reachable paths while avoiding moves that caused the player to become trapped.

## 2. Connecting to the service and interpreting responses

The service could be accessed with netcat:

```bash
nc 34.100.195.217 5002
```

The initial banner showed the starting point and the number of exits from that cell. After each command, the server returned feedback that could be used to guide exploration:

| Server response | Meaning | Solver action |
|---|---|---|
| `Moved. (exits: N)` | The move succeeded and the player entered an adjacent cell. `N` is the number of exits reported for that cell. | Update the current coordinate and continue exploring. |
| `Blocked by a wall.` | The requested direction is not traversable. | Keep the current coordinate unchanged and try another direction. |
| `You're trapped!` | The attempted branch is fatal. | Reconnect and replay the known path to return to the last safe cell, then try another branch. |
| `Exit reached! Flag: ...` | The exit has been reached. | Stop the search and record the flag. |

The `exits` count provided useful extra information, but did not identify which directions were open. Each candidate direction therefore still had to be tested individually.

## 3. Exploration strategy

I first used a few manual probes to understand the protocol and the movement rules. At the start, `w`, `a`, and `s` were blocked, while `d` moved into the maze. Further tests showed that ordinary moves could be reversed with the opposite direction, but some branches returned `You're trapped!`.

To avoid guessing complete movement strings, I automated exploration with a Python TCP socket client and a depth-first search (DFS) routine.

### Coordinate model

The starting cell was represented as `(0, 0)`. Each direction was mapped to a coordinate offset:

```python
delta = {
    'w': (0, 1),
    's': (0, -1),
    'a': (-1, 0),
    'd': (1, 0),
}
```

For example, a successful `d` move changes `(x, y)` to `(x + 1, y)`, while a successful `s` move changes it to `(x, y - 1)`. A set named `visited` kept track of coordinates already reached, preventing the search from repeatedly exploring the same cell.

### DFS, backtracking, and trap recovery

At each cell, the solver tried directions in the order `s`, `d`, `w`, `a`. The response determined what happened next:

1. **Blocked move:** The player did not move, so the coordinate and current path stayed unchanged.
2. **Successful move:** The destination was added to `visited`, the direction was appended to the current path, and DFS recursively explored the new cell.
3. **Trap:** The solver opened a fresh connection and replayed the current safe path from the start. This restored the session to the cell from which the unsafe direction had been attempted.
4. **Backtracking:** When a branch had been explored, the solver sent the opposite direction to return to the parent cell. If that reverse move failed, it reconnected and replayed the path up to the parent.
5. **Exit:** As soon as a response contained `Shaastra{`, the solver saved the path and stopped exploring.

The reverse-direction mapping was:

```python
opp = {
    'w': 's',
    's': 'w',
    'a': 'd',
    'd': 'a',
}
```

The search was limited to a depth of 25 moves. The successful route required 24 moves, so it was within this limit. The final run reported 66 visited coordinates.

## 4. Python solver

The following is the Python socket-and-DFS solver used for the successful exploration. It connects to the remote service, reads the prompt, sends movement commands, parses the responses, tracks coordinates, and recovers from traps by reconnecting and replaying the current path.

Save it as `maze_solver.py` and run it with Python 3:

```bash
python3 maze_solver.py
```

```python
import socket

# Opposite direction for backtracking.
opp = {
    'w': 's',
    's': 'w',
    'a': 'd',
    'd': 'a',
}

# Coordinate change for each movement command.
delta = {
    'w': (0, 1),
    's': (0, -1),
    'a': (-1, 0),
    'd': (1, 0),
}


class Maze:
    def __init__(self):
        self.s = None
        self.connect()

    def connect(self):
        """Open a fresh connection and consume the initial prompt."""
        if self.s:
            try:
                self.s.close()
            except OSError:
                pass

        self.s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self.s.settimeout(1.5)
        self.s.connect(('34.100.195.217', 5002))
        self.read_until_prompt()

    def read_until_prompt(self):
        """Read server output until the next prompt or a terminal response."""
        data = b''
        while True:
            try:
                chunk = self.s.recv(4096)
                if not chunk:
                    return data.decode(errors='ignore')

                data += chunk
                text = data.decode(errors='ignore')

                if (
                    'Move>' in text
                    or 'Shaastra' in text
                    or 'trapped' in text.lower()
                    or 'flag' in text.lower()
                    or 'died' in text.lower()
                    or "You're" in text
                ):
                    return text

            except socket.timeout:
                return data.decode(errors='ignore')

    def move(self, direction):
        """Send one movement command and return the server response."""
        self.s.send((direction + '\n').encode())
        return self.read_until_prompt()

    def close(self):
        if self.s:
            try:
                self.s.close()
            except OSError:
                pass


maze = Maze()
path = []                 # Current safe route from the start to the current cell.
pos = (0, 0)              # Current coordinate.
visited = {(0, 0)}        # Coordinates already explored.
found = None              # Set when the flag is received.
max_depth = 25


def dfs(depth=0):
    """Explore the maze using depth-first search and backtracking."""
    global found, pos

    if found or depth > max_depth:
        return

    # Direction order used during the recorded search.
    order = 'sdwa'

    for direction in order:
        if found:
            return

        dx, dy = delta[direction]
        newpos = (pos[0] + dx, pos[1] + dy)

        # Do not revisit a coordinate already explored.
        if newpos in visited:
            continue

        response = maze.move(direction)
        short_response = response.strip().replace('\n', ' ')[:100]
        print(
            f"{''.join(path)}{direction}@{newpos}: {short_response}",
            flush=True,
        )

        # Success condition: the server has returned the flag.
        if 'Shaastra{' in response:
            found = (''.join(path + [direction]), response)
            return

        # A trap ends the current session. Reconnect and replay the
        # known-safe path to restore the position at the current DFS cell.
        if (
            'trapped' in response.lower()
            or 'died' in response.lower()
            or "You're trapped" in response
        ):
            print('*** TRAP, restart ***', flush=True)
            maze.connect()

            cur = (0, 0)
            for move in path:
                maze.move(move)
                dxm, dym = delta[move]
                cur = (cur[0] + dxm, cur[1] + dym)

            pos = cur
            continue

        # A wall means the player remains at the same coordinate.
        if 'Blocked' in response and 'Moved' not in response:
            continue

        # A successful move: mark the new coordinate and explore it.
        if 'Moved' in response:
            path.append(direction)
            visited.add(newpos)

            oldpos = pos
            pos = newpos
            dfs(depth + 1)

            if found:
                return

            # The child branch is exhausted; return to the parent cell.
            back = opp[direction]
            back_response = maze.move(back)

            if 'Moved' not in back_response:
                # If ordinary backtracking fails, restore the parent
                # position by reconnecting and replaying the parent path.
                print('Back failed, restart', flush=True)
                maze.connect()

                cur = (0, 0)
                for move in path[:-1]:
                    maze.move(move)
                    dxm, dym = delta[move]
                    cur = (cur[0] + dxm, cur[1] + dym)

                pos = cur
            else:
                pos = oldpos

            path.pop()


try:
    dfs()
    print('\n=== FOUND ===', flush=True)
    print(found)
    print('Visited:', len(visited))
finally:
    maze.close()
```

## 5. Successful route

The search eventually found the following route from the starting cell:

```text
ddssssddddddssddddssssss
```

Grouped into consecutive runs, the route is:

| Segment | Number of moves | Direction |
|---|---:|---|
| `dd` | 2 | Right |
| `ssss` | 4 | Down |
| `dddddd` | 6 | Right |
| `ss` | 2 | Down |
| `dddd` | 4 | Right |
| `ssssss` | 6 | Down |
| **Total** | **24** | |

With the coordinate convention above, the route finishes at `(12, -12)` relative to the start `(0, 0)`. The service accepted each move along this route. On the final `s` move, it returned the exit-success message and the flag.

## 6. Final server output and flag

The successful run ended with the following output:

```text
ddssssddddddssddddssssss@(12, -12): Exit reached! Flag: Shaastra{y0u_3sc4p3d_th3_gl4d3_n0w_run_m4z3_runn3r}

=== FOUND ===
('ddssssddddddssddddssssss', 'Exit reached! Flag: Shaastra{y0u_3sc4p3d_th3_gl4d3_n0w_run_m4z3_runn3r}')
Visited: 66
```

Therefore, the flag is:

```text
Shaastra{y0u_3sc4p3d_th3_gl4d3_n0w_run_m4z3_runn3r}
```

## 7. Takeaway

The key to this challenge was treating the remote service as an interactive source of maze information. The responses distinguished valid moves, walls, traps, and the exit. A coordinate-based DFS explored the maze systematically, while reverse moves handled ordinary backtracking and reconnect-and-replay recovery handled fatal branches. This made it possible to find the exit without a maze map, downloadable binary, or external challenge files.
