/* The module loaders of this port and how a file finds its own.
 * Replaces libxmp's format.c. */
#include "common.h"
#include "format.h"

extern const struct format_loader libxmp_loader_symmod, libxmp_loader_j2b, libxmp_loader_pt36;
extern const struct format_loader libxmp_loader_digi;
extern const struct format_loader libxmp_loader_dt;
extern const struct format_loader libxmp_loader_ims;
extern const struct format_loader libxmp_loader_mo3, libxmp_loader_plm, libxmp_loader_c67;
extern const struct format_loader libxmp_loader_dmf, libxmp_loader_ams, libxmp_loader_gt2;
extern const struct format_loader libxmp_loader_cba, libxmp_loader_etx, libxmp_loader_gmc, libxmp_loader_xmf;
extern const struct format_loader libxmp_loader_gtk;
extern const struct format_loader libxmp_loader_dsym;
extern const struct format_loader libxmp_loader_itp;
extern const struct format_loader libxmp_loader_puma;
extern const struct format_loader libxmp_loader_ftm;
static const struct {
	const struct format_loader *loader;
	char codec[8];
	const char *ext;	/* extensions that try this loader first */
} formats[] = {
	/* The order matters: the later tests are weaker. */
	{ &libxmp_loader_symmod, "SymMOD", "symmod" },
	{ &libxmp_loader_j2b, "J2B", "j2b" },
	{ &libxmp_loader_cba, "CBA", "cba" },
	{ &libxmp_loader_etx, "ETX", "etx" },
	{ &libxmp_loader_gtk, "GTK", "gtk" },
	{ &libxmp_loader_dsym, "DSYM", "dsym" },
	{ &libxmp_loader_itp, "ITP", "itp" },
	{ &libxmp_loader_ftm, "FTM", "ftm" },
	{ &libxmp_loader_gt2, "GT2", "gt2" },
	{ &libxmp_loader_dmf, "DMF", "dmf" },
	{ &libxmp_loader_ams, "AMS", "ams" },
	{ &libxmp_loader_plm, "PLM", "plm" },
	{ &libxmp_loader_mo3, "MO3", "mo3" },
	{ &libxmp_loader_xm, "XM", "xm oxm" },
	{ &libxmp_loader_pt36, "PT36", "pt36" },
	{ &libxmp_loader_mod, "MOD", "mod nst wow" },
	{ &libxmp_loader_it, "IT", "it" },
	{ &libxmp_loader_s3m, "S3M", "s3m" },
	{ &libxmp_loader_flt, "MOD", "" },
	{ &libxmp_loader_st, "MOD", "m15 stk" },
	{ &libxmp_loader_stm, "STM", "stm" },
	{ &libxmp_loader_stx, "STX", "stx" },
	{ &libxmp_loader_mtm, "MTM", "mtm" },
	{ &libxmp_loader_ice, "MOD", "ice st26" },
	{ &libxmp_loader_imf, "IMF", "imf" },
	{ &libxmp_loader_ptm, "PTM", "ptm" },
	{ &libxmp_loader_mdl, "MDL", "mdl" },
	{ &libxmp_loader_ult, "ULT", "ult" },
	{ &libxmp_loader_liq, "LIQ", "liq" },
	{ &libxmp_loader_no, "LIQ", "" },
	{ &libxmp_loader_masi, "PSM", "psm" },
	{ &libxmp_loader_masi16, "PSM", "" },
	{ &libxmp_loader_amf, "AMF", "amf" },
	{ &libxmp_loader_asylum, "AMF", "asy" },
	{ &libxmp_loader_gdm, "GDM", "gdm" },
	{ &libxmp_loader_mmd1, "MED", "mmd med" },
	{ &libxmp_loader_mmd3, "MED", "" },
	{ &libxmp_loader_med2, "MED", "" },
	{ &libxmp_loader_med3, "MED", "" },
	{ &libxmp_loader_med4, "MED", "" },
	{ &libxmp_loader_rtm, "RTM", "rtm" },
	{ &libxmp_loader_chip, "MOD", "" },
	{ &libxmp_loader_dbm, "DBM", "dbm" },
	{ &libxmp_loader_emod, "MOD", "" },
	{ &libxmp_loader_okt, "OKT", "okt" },
	{ &libxmp_loader_sfx, "SFX", "sfx sfx2 mms" },
	{ &libxmp_loader_far, "FAR", "far" },
	{ &libxmp_loader_umx, "UMX", "umx" },
	{ &libxmp_loader_uni, "UNI", "uni" },
	{ &libxmp_loader_dsm, "DSM", "dsm" },
	{ &libxmp_loader_mt2, "MT2", "mt2" },
	{ &libxmp_loader_digi, "DIGI", "digi" },
	{ &libxmp_loader_dt, "DTM", "dtm" },
	{ &libxmp_loader_ims, "IMS", "ims" },
	{ &libxmp_loader_c67, "C67", "c67" },
	{ &libxmp_loader_669, "669", "669" },
	{ &libxmp_loader_gmc, "GMC", "gmc" },
	{ &libxmp_loader_xmf, "XMF", "xmf" },
	{ &libxmp_loader_puma, "PUMA", "puma" },
};

static int has_word(const char *list, const char *word)
{
	size_t n = strlen(word);

	while (*list) {
		if (!strncmp(list, word, n) && (list[n] == ' ' || list[n] == '\0'))
			return 1;
		while (*list && *list++ != ' ') ;
	}
	return 0;
}

static int matches(int i, HIO_HANDLE *h, char *title)
{
	if (hio_seek(h, 0, SEEK_SET) < 0)
		return 0;
	hio_error(h);
	if (title)
		title[0] = '\0';
	i = formats[i].loader->test(h, title, 0);
	hio_free_scratch(h);
	return i == 0;
}

/* Legacy .mod compatibility includes some truncated 15-sample rips.
 * Named .m15 and .stk inputs must carry every referenced pattern and PCM
 * byte. The normal Soundtracker probe has already checked the order count. */
static int complete_st(HIO_HANDLE *h)
{
	uint8 header[600];
	if (hio_seek(h, 0, SEEK_SET) || hio_read(header, 1, 600, h) != 600 || header[470] > 128)
		return 0;
	long need = 600;
	for (int i = 0; i < 15; ++i) need += 2 * readmem16b(header + 42 + 30 * i);
	int patterns = 0;
	for (int i = 0; i < header[470]; ++i) patterns = MAX(patterns, header[472 + i] + 1);
	return need + 1024L * patterns <= hio_size(h);
}

/* The loader for a file, or NULL. ext: lower case extension, tried first.
 * title: XMP_NAME_SIZE bytes or NULL. */
const struct format_loader *libxmp_find_format(HIO_HANDLE *h, const char *ext, char *title, const char **codec)
{
	int first = -1, i;

	for (i = 0; ext[0] && i < ARRAY_SIZE(formats); i++) {
		if (has_word(formats[i].ext, ext)) {
			first = i;
			break;
		}
	}
	if (first < 0 || !matches(first, h, title)) {
		for (i = 0; i < (int)ARRAY_SIZE(formats); i++) {
			if (i != first && matches(i, h, title))
				break;
		}
		if (i == (int)ARRAY_SIZE(formats))
			return NULL;
		first = i;
	}
	if (formats[first].loader == &libxmp_loader_st && has_word("m15 stk", ext) && !complete_st(h))
		return NULL;
	*codec = formats[first].codec;
	return formats[first].loader;
}
