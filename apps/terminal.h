// User-owned terminal state survives view switches and foreground programs.
// Reserve one write row in addition to the 96 completed scrollback rows.
enum { ROWS = 96 + 1, HISTORY = 12, LIMIT = 128 };
typedef struct {
    char rows[ROWS][121];
    char history[HISTORY][LIMIT + 1], draft[LIMIT + 1], line[LIMIT + 1], prompt[33];
    int cols, visible, zoom;
    int first, count, column, scroll, cursor, used, back;
} Terminal;
