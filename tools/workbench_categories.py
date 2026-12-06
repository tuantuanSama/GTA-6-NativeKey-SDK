"""Category names shared with the Rust workbench and aliases for older catalogs."""

ON_FOOT = 'On Foot / Exploration and Movement'
ROAD = 'Vehicle / Road'
PASSENGER = 'Vehicle / General and Passenger Controls'

# Compatibility with the exact category strings in older local catalogs.
_LEGACY = {
    '\u5f92\u6b65 \u00b7 \u63a2\u7d22\u4e0e\u79fb\u52a8': ON_FOOT,
    '\u7269\u54c1\u4e0e\u73af\u5883\u4e92\u52a8': ON_FOOT,
    '\u8f7d\u5177 \u00b7 \u9646\u8def': ROAD,
    '\u8f7d\u5177 \u00b7 \u901a\u7528\u3001\u4e58\u5458\u4e0e\u64cd\u4f5c\u5165\u53e3': PASSENGER,
    '\u8f7d\u5177 \u00b7 \u822a\u7a7a': 'Vehicle / Air',
    '\u7279\u6b8a\u72b6\u6001 \u00b7 \u964d\u843d\u4f1e\u3001\u5012\u5730\u3001\u52a8\u7269\u4e0e\u591a\u4eba': 'Special States / Parachuting, Downed, Animals and Multiplayer',
    '\u5f92\u6b65 \u00b7 \u6e38\u6cf3': 'On Foot / Swimming',
    '\u83dc\u5355\u3001HUD\u3001\u8f6e\u76d8\u4e0e\u56de\u653e': 'Menus, HUD, Wheels and Replay',
    '\u5c0f\u6e38\u620f \u00b7 \u5065\u8eab\u5019\u9009': 'Minigames / Workout Candidates',
    '\u5c0f\u6e38\u620f \u00b7 \u4f53\u80b2\u4e0e\u4f11\u95f2': 'Minigames / Sports and Leisure',
    '\u8f7d\u5177 \u00b7 \u540e\u5907\u7bb1': 'Vehicle / Trunk',
}


def english_category(category):
    return _LEGACY.get(category, category)
