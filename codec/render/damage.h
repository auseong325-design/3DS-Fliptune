// Deterministic host-only damage and allocation fault injection.
static uint32_t seed = 1147;
static uint32_t random_word(void)
{
    seed ^= seed << 13;
    seed ^= seed >> 17;
    return seed ^= seed << 5;
}

static int damage(uint32_t *h, unsigned rounds)
{
    // One time in eight the damage is in a file beside the song, when there are any but the bank.
    unsigned opened = 0, played = 0, near = files > 1 + !!self;
    for (unsigned i = 0; i < rounds; ++i) {
        size_t len = h[1], all = beside[0].size;
        uint8_t *into = data;
        bool other_one = near && i % 8 == 7;
        if (other_one) into = (uint8_t *)beside[0].data, beside[0].size = random_word() % all + 1;
        else if (i % 4) len = random_word() % len + 1;
        unsigned at = random_word() % (other_one ? all : len);
        if (i % 8 == 4) at %= 16;
        unsigned diff = (random_word() & 255) | 1;
        into[at] ^= diff;
        // Every second time the memory runs out at some place.
        if (self) self->size = len;
        options.budget = i % 2 ? 8192 + random_word() % (1 << random_word() % 8 << 14) : 0;
        rnd_t *r = rnd_open_with(h[0], self ? NULL : data, len, 0, h[2], &options);
        if (r) {
            opened++;
            int n = 0;
            for (int k = 0; k < 4 && n >= 0; k++) {
                n = rnd_read(r, out, 1021);
                if (n > 1021) abort();
                if (n == 1021) played += k == 3;
                else break;
            }
            if (n >= 0 && i % 16 == 0 && !rnd_seek(r, random_word() % 60000)) rnd_read(r, out, 17);
            rnd_close(r);
        }
        into[at] ^= diff;
        beside[0].size = all;
    }
    fprintf(stderr, "%u mutations, %u opened, %u played\n", rounds, opened, played);
    return 0;
}
