// The kernel dispatches shell commands only after the desktop has yielded.
#define T (&S->terminal)
static void copy_line(char *out, const char *in) {
    while ((*out++ = *in++)) {
    }
}
static void next_row(void) {
    if (T->count == ROWS)
        T->first = (T->first + 1) % ROWS;
    else
        T->count++;
    T->column = 0;
    T->rows[(T->first + T->count - 1) % ROWS][0] = 0;
}
static void append(const char *s, int n) {
    for (int i = 0; i < n; i++) {
        char c = s[i];
        if (c == '\f') {
            T->count = T->column = T->first = 0;
            continue;
        }
        if (!T->count)
            next_row();
        if (c == '\n') {
            next_row();
            continue;
        }
        if (T->column == COLS)
            next_row();
        char *row = T->rows[(T->first + T->count - 1) % ROWS];
        row[T->column++] = (c >= 32 && c < 127) ? c : ' ';
        row[T->column] = 0;
    }
}
static void update_prompt(void) {
    long n = call(13, 0, 0, (U)T->prompt, 32);
    T->prompt[n < 0 ? 0 : n] = 0;
}
static void receive_output(void) {
    char bytes[512];
    for (int offset = 0;;) {
        long n = call(12, offset, 0, (U)bytes, sizeof bytes);
        if (n <= 0)
            break;
        append(bytes, n);
        offset += n;
    }
    if (T->column)
        next_row();
    update_prompt();
}
// A trailing newline reserves an empty row for the next write. Never
// include that row in either the scroll range or the rendered page.
static int output_rows(void) {
    return T->count - (T->count && !T->column);
}
static int edit(int key) {
    int size = length(T->line), pos = T->cursor;
    if (key == 512 + 0x49 || key == 512 + 0x51) {
        int max = output_rows() > VISIBLE ? output_rows() - VISIBLE : 0;
        int offset = T->scroll + (key == 512 + 0x49 ? VISIBLE - 1 : 1 - VISIBLE);
        T->scroll = offset < 0 ? 0 : offset > max ? max : offset;
        return 0;
    }
    T->scroll = 0;
    if (key == 13) {
        append(T->prompt, length(T->prompt));
        append(T->line, size);
        next_row();
        if (size) {
            copy_line(T->history[T->used % HISTORY], T->line);
            T->used++;
        }
        int close = size == 4 && T->line[0] == 'e' && T->line[1] == 'x' && T->line[2] == 'i' &&
                    T->line[3] == 't';
        if (!close)
            call(11, (U)T->line, size, 0, 0);
        T->line[0] = T->cursor = T->back = 0;
        return close ? 1 : 2;
    }
    if (key == 512 + 0x48 || key == 512 + 0x50) {
        if (!T->back)
            copy_line(T->draft, T->line);
        if (key == 512 + 0x48 && T->back < HISTORY && T->back < T->used)
            T->back++;
        if (key == 512 + 0x50 && T->back)
            T->back--;
        copy_line(T->line, T->back ? T->history[(T->used - T->back) % HISTORY] : T->draft);
        T->cursor = length(T->line);
    } else if (key == 512 + 0x4b && pos)
        T->cursor--;
    else if (key == 512 + 0x4d && pos < size)
        T->cursor++;
    else if (key == 512 + 0x47)
        T->cursor = 0;
    else if (key == 512 + 0x4f)
        T->cursor = size;
    else if ((key == 8 && pos) || (key == 512 + 0x53 && pos < size)) {
        if (key == 8)
            pos = --T->cursor;
        for (int i = pos; i < size; i++)
            T->line[i] = T->line[i + 1];
    } else if (key >= 32 && key < 127 && size < LIMIT) {
        for (int i = size; i >= pos; i--)
            T->line[i + 1] = T->line[i];
        T->line[T->cursor++] = key;
    }
    return 0;
}
static void draw_terminal(int x, int y) {
    if (!T->prompt[0]) {
        update_prompt();
        const char *welcome = "Open Os   /   Type help for commands.\n";
        append(welcome, length(welcome));
    }
    box(x, y, 560, 320, 0x18192c, 18);
    box(x, y, 560, 42, 0x30324e, 16);
    box(x, y + 22, 560, 20, 0x30324e, 0);
    box(x + 17, y + 14, 14, 14, 0xfb696d, 7);
    label(x + 43, y + 13, "Close", 0xc5cade, 1);
    label(x + 248, y + 13, "Terminal", WHITE, 1);
    label(x + 428, y + 13, T->scroll ? "Scrollback" : "PgUp / PgDn", 0xbdbfda, 1);
    int end = output_rows() - T->scroll;
    int start = end > VISIBLE ? end - VISIBLE : 0;
    for (int i = start; i < end; i++)
        label(x + 24, y + 51 + (i - start) * 17, T->rows[(T->first + i) % ROWS], 0xe5e6fa, 1);
    box(x + 16, y + 264, 528, 39, 0x25283e, 7);
    int prefix = length(T->prompt);
    label(x + 24, y + 275, T->prompt, 0x76e6bf, 1);
    int width = COLS - prefix;
    int skip = T->cursor >= width ? T->cursor - width + 1 : 0;
    int n = length(T->line) - skip;
    call(6, (U)(T->line + skip), n > width ? width : n, pair(x + 24 + 8 * prefix, y + 275),
         pair(1, WHITE));
    box(x + 24 + 8 * (prefix + T->cursor - skip), y + 275, 2, 16, 0x90ffdc, 0);
}
