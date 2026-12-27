/^#undef MULT16_32_Q15$/,/^#define MULT16_32_Q15(/c\
#undef MULT16_32_Q15\
#define MULT16_32_Q15(a,b) ((opus_val32)(((opus_int64)(opus_val16)(a)*(b))>>15))
