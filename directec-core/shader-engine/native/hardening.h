// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Included before the sources of Fossilize. RapidJSON only checks the types of what it
// reads with this macro, which release builds leave out.
#pragma once

#define RAPIDJSON_ASSERT(x) \
    do {                    \
        if (!(x))           \
            __builtin_trap(); \
    } while (0)
