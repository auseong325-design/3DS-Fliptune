/* SPDX-License-Identifier: LGPL-2.1-or-later
 * Comes before every file of FFmpeg. Nobody reads its reports (fetch.sh has switched them off), and their words alone take
 * a hundred kilobytes of the console. To a compiler a call that changes nothing and gives nothing back is no call. */
#ifndef __ASSEMBLER__
#pragma GCC diagnostic ignored "-Wattributes"
#pragma GCC diagnostic ignored "-Wredundant-decls"
__attribute__((const)) void av_log(void *, int, const char *, ...);
__attribute__((const)) void av_log_once(void *, int, int, int *, const char *, ...);
__attribute__((const)) void avpriv_request_sample(void *, const char *, ...);
__attribute__((const)) void avpriv_report_missing_feature(void *, const char *, ...);
#endif
