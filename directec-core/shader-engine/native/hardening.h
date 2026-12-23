// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#pragma once

#define RAPIDJSON_ASSERT(x) \
    do {                    \
        if (!(x))           \
            __builtin_trap(); \
    } while (0)
