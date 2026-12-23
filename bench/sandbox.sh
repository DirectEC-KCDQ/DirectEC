#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
# Runs a program in the files of Android, as an application: same kind of user, no
# privilege, and the filter of system calls of the phone (see app_filter.py). There is no
# SELinux, no graphics memory, and none of the services of the system, but for the names of
# the Internet if names.py runs.
# usage: sandbox.sh <folder of Android> <filter> <command>...
set -euo pipefail
root=$1
filter=$2
shift 2
# As the `init` of Android does.
ulimit -n 32768 -s 8192
exec bwrap --unshare-user --uid 10123 --gid 10123 --unshare-pid --unshare-uts --hostname localhost \
    --die-with-parent --bind "$root" / --dev /dev \
    --bind-try "$root/names" /dev/socket/dnsproxyd --proc /proc --ro-bind /sys /sys --clearenv \
    --setenv PATH /system/bin --setenv ANDROID_ROOT /system --setenv ANDROID_DATA /data \
    --setenv ANDROID_I18N_ROOT /apex/com.android.i18n --setenv ANDROID_TZDATA_ROOT /apex/com.android.tzdata \
    --setenv HOME /data/user/0/com.directec --setenv TMPDIR /data/user/0/com.directec/cache \
    --chdir / --seccomp 3 "$@" 3< "$filter"
