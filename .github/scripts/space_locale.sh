#!/bin/sh
# Builds a glibc locale identical to en_US, for ISO-8859-1, except that its
# `space` class also holds U+0085 and U+00A0, so its isspace() counts bytes
# 0x85 and 0xA0 as spaces, as some C libraries' locales do and no glibc one
# does. Postgres splits the `options` startup parameter wherever isspace()
# says so under the database's LC_CTYPE, so on a database with this locale a
# non-ASCII search_path sent there would end early at such a byte, inside a
# character such as `à`; step 10's search_path test shows morm never sends
# one there (R-0109).
#
# Usage: space_locale.sh OUT
#
# OUT is the compiled locale's directory, named for the locale, such as
# /usr/lib/locale/morm_space.ISO-8859-1, or a directory under LOCPATH. ci.yml
# runs it in the Postgres service container; the test helper runs it for a
# server it starts itself.
#
# covers: R-0109
set -eu
out=$1
src=$(mktemp -d)
trap 'rm -r "$src"' EXIT
mkdir "$src/locales"
sed '/^space \//{n;s#<U0020>;#<U0020>;<U0085>;<U00A0>;#}' \
    /usr/share/i18n/locales/i18n_ctype >"$src/locales/morm_ctype"
grep -q '<U0020>;<U0085>;<U00A0>;' "$src/locales/morm_ctype"
sed 's/^copy "i18n_ctype"$/copy "morm_ctype"/' \
    /usr/share/i18n/locales/i18n >"$src/locales/morm_i18n"
grep -q '^copy "morm_ctype"$' "$src/locales/morm_i18n"
sed 's/^copy "i18n"$/copy "morm_i18n"/' \
    /usr/share/i18n/locales/en_US >"$src/locales/morm_space"
grep -q '^copy "morm_i18n"$' "$src/locales/morm_space"
mkdir -p "$(dirname "$out")"
# -c writes the locale despite warnings, such as a character in two classes,
# and then some glibc versions exit 1; whether it was written is checked below.
if ! I18NPATH=$src localedef -c -i morm_space -f ISO-8859-1 "$out"; then
    echo "localedef warned; checking that $out was written" >&2
fi
test -f "$out/LC_CTYPE"
