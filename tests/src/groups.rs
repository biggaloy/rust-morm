//! Step 08: the test app's global groups, declared once here, in a crate the
//! models' crates (`tests/tests/groups.rs`) depend on (R-0271).
//!
//! `admin`, `staff` and `moderator` are bits 1 to 3, after `sudo` at bit 0,
//! and `g004` to `g066` fill the list past 64 entries, so the app's mask is
//! two words. The modules below declare lists of other sizes, each its own
//! app, for the sizes `groups!` counts (R-0283).

morm::groups!(
    admin, staff, moderator, g004, g005, g006, g007, g008, g009, g010, g011, g012, g013, g014,
    g015, g016, g017, g018, g019, g020, g021, g022, g023, g024, g025, g026, g027, g028, g029,
    g030, g031, g032, g033, g034, g035, g036, g037, g038, g039, g040, g041, g042, g043, g044,
    g045, g046, g047, g048, g049, g050, g051, g052, g053, g054, g055, g056, g057, g058, g059,
    g060, g061, g062, g063, g064, g065, g066,
);

/// 63 groups and `sudo`: 64 entries, one word.
pub mod exact64 {
    morm::groups!(
        e01, e02, e03, e04, e05, e06, e07, e08, e09, e10, e11, e12, e13, e14, e15, e16, e17, e18,
        e19, e20, e21, e22, e23, e24, e25, e26, e27, e28, e29, e30, e31, e32, e33, e34, e35, e36,
        e37, e38, e39, e40, e41, e42, e43, e44, e45, e46, e47, e48, e49, e50, e51, e52, e53, e54,
        e55, e56, e57, e58, e59, e60, e61, e62, e63
    );
}

/// 64 groups and `sudo`: 65 entries, two words.
pub mod exact65 {
    morm::groups!(
        e01, e02, e03, e04, e05, e06, e07, e08, e09, e10, e11, e12, e13, e14, e15, e16, e17, e18,
        e19, e20, e21, e22, e23, e24, e25, e26, e27, e28, e29, e30, e31, e32, e33, e34, e35, e36,
        e37, e38, e39, e40, e41, e42, e43, e44, e45, e46, e47, e48, e49, e50, e51, e52, e53, e54,
        e55, e56, e57, e58, e59, e60, e61, e62, e63, e64
    );
}

/// Only `sudo`: an app with no groups of its own still has it.
pub mod only_sudo {
    morm::groups!();
}

/// 200 groups and `sudo`: four words, with no limit to configure (R-0285).
pub mod many {
    morm::groups!(
        m000, m001, m002, m003, m004, m005, m006, m007, m008, m009, m010, m011, m012, m013, m014,
        m015, m016, m017, m018, m019, m020, m021, m022, m023, m024, m025, m026, m027, m028, m029,
        m030, m031, m032, m033, m034, m035, m036, m037, m038, m039, m040, m041, m042, m043, m044,
        m045, m046, m047, m048, m049, m050, m051, m052, m053, m054, m055, m056, m057, m058, m059,
        m060, m061, m062, m063, m064, m065, m066, m067, m068, m069, m070, m071, m072, m073, m074,
        m075, m076, m077, m078, m079, m080, m081, m082, m083, m084, m085, m086, m087, m088, m089,
        m090, m091, m092, m093, m094, m095, m096, m097, m098, m099, m100, m101, m102, m103, m104,
        m105, m106, m107, m108, m109, m110, m111, m112, m113, m114, m115, m116, m117, m118, m119,
        m120, m121, m122, m123, m124, m125, m126, m127, m128, m129, m130, m131, m132, m133, m134,
        m135, m136, m137, m138, m139, m140, m141, m142, m143, m144, m145, m146, m147, m148, m149,
        m150, m151, m152, m153, m154, m155, m156, m157, m158, m159, m160, m161, m162, m163, m164,
        m165, m166, m167, m168, m169, m170, m171, m172, m173, m174, m175, m176, m177, m178, m179,
        m180, m181, m182, m183, m184, m185, m186, m187, m188, m189, m190, m191, m192, m193, m194,
        m195, m196, m197, m198, m199
    );
}
