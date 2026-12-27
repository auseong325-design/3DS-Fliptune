#!/bin/bash
# From this checkout: bash art/voice/exchange.sh
set -euo pipefail
s=$(realpath ../../../release-054/src/player/studio.twl)
b="$CARGO_TARGET_DIR/voice"
mkdir -p "$b"
gcc -O2 -I"$s" -x c - "$s/adpcm.c" -lm -o "$b/dsi" <<'C'
#include <assert.h>
#include <stdio.h>
#include <string.h>
#include "adpcm.h"
int main(int argc, char **argv) {
    uint8_t head[512], block[256];
    int16_t pcm[505];
    ima_t state = {0};
    for (int high = 0; high <= 1; high++) {
        if (argc == 1) {
            FILE *f = fopen(high ? "dsi-pcm.wav" : "dsi-ima.wav","wb");
            wav_head(head, high, 505*40);
            fwrite(head,1,512,f);
            for (int i=0; i<40; i++) {
                for (int k=0; k<505; k++) pcm[k]=k*10+i;
                if (high) fwrite(pcm,2,505,f);
                else {ima_encode(&state,pcm,block);fwrite(block,1,256,f);}
            }
            fclose(f);
        } else {
            FILE *f=fopen(high ? "ctr-pcm.wav" : "ctr-ima.wav","rb");
            assert(f);
            fseek(f,0,SEEK_END);
            long n=ftell(f);
            rewind(f);
            assert(fread(head,1,512,f)==512);
            wav_t w;
            assert(wav_read(head,512,n,&w));
            assert(w.rate==16364 && w.frames==33001 && w.pcm==high);
            if (high) assert(fread(pcm,2,505,f)==505);
            else {assert(fread(block,1,256,f)==256);assert(ima_decode(block,256,pcm)==505);}
            assert(pcm[0]==-10000 && pcm[504]>=-9500 && pcm[504]<=-9492);
            fclose(f);
        }
    }
}
C
(cd "$b" && ./dsi)
FT_VOICE_EXCHANGE="$b" cargo test -q -p ft-table --lib voice::tests::exchange
(cd "$b" && ./dsi read)
echo "DSi <-> CTR: PCM and IMA passed"
