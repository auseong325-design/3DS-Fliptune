#include "dec.h"
int main(int argc, char **argv) {
    int err, rate;
    int32_t pcm[2];
    Dec *d = dec_open(argc, 44100, 2, 0, 0, &err);
    if (!d) return err;
    int n = dec_packet(d, (const uint8_t *)argv[0], 1, pcm, 1, &rate);
    dec_flush(d);
    dec_close(d);
    return n;
}
