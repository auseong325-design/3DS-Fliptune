// SPDX-License-Identifier: GPL-3.0-only
// Reads an LRC file as the DSi edition does, says which lines it found, and writes it as that edition does.
#include <stdio.h>
#include <string.h>
#include "sync_list.h"
static bool put(void *to, const void *data, size_t n) { return fwrite(data, 1, n, to) == n; }
int main(void)
{
    static char data[SYNC_BYTES];
    FILE *f = fopen("ours.lrc", "rb");
    const size_t n = fread(data, 1, sizeof data, f);
    fclose(f);
    sync_t s;
    memset(&s, 0, sizeof s);
    if (sync_read(&s, data, n, NULL) != SYNC_OK) return 1;
    f = fopen("lines.txt", "wb");
    for (int i = 0; i < s.count; i++) {
        char line[200];
        sync_show(&s, i, line, sizeof line);
        fprintf(f, "%d %s\n", (int)s.line[i].ms, line);
    }
    fclose(f);
    f = fopen("theirs.lrc", "wb");
    const bool ok = sync_write(&s, NULL, put, f);
    fclose(f);
    return !ok;
}
