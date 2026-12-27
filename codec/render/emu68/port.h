// Fliptune, 26 December 2026. See SOURCES.md for changes to emu68.
#pragma once
#define EMU68_EXTERN extern
#define EMU68_MONOLITIC
#define HAVE_ASSERT_H
#define HAVE_LIMITS_H
#define HAVE_STDINT_H
#define INT68_BITS 32
#if defined(__arm__) && defined(__GNUC__)
#pragma GCC optimize ("Os")
#endif
