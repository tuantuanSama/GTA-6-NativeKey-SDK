"""Join requested state/gesture rows to checked physical-source chains in a built RPF."""
import argparse
import hashlib
import json
from collections import Counter, defaultdict
from pathlib import Path

from native_action_archive import ActionTable, COMMANDS, PHYSICAL_NAMES, joaat, spans, u32


# ref = matching native source; partial = incomplete route, aliases or a gesture; shared = a
# generic action would need an exclusive context; unknown = no defensible native binding.
# The second/third columns identify candidate actions, even when the package still uses a pad.
ROWS = """
foot.move|ref|MOVE_UP_ONLY MOVE_DOWN_ONLY MOVE_LEFT_ONLY MOVE_RIGHT_ONLY MOVE_LR MOVE_UD|Readback confirms the four directions and two signed keyboard axes subscribed to by the OnFoot subgroup.
foot.look|partial|LOOK_LR LOOK_UD|Both relative mouse axes were read back. Delta handling, sensitivity, and direction still need in-game verification.
foot.sprint|ref|SPRINT
foot.jump|ref|JUMP
foot.crouch|ref|DUCK
foot.rest|shared|DUCK|Resting and crouching share Ctrl. The handler for hold-to-rest has not been located.
foot.cover|ref|COVER
foot.look_back|ref|LOOK_BEHIND
foot.holster|partial|TOGGLE_HOLSTER OPEN_WHEEL_MENU|Both actions use Tab. Verify whether holding Tab to open the wheel also draws or holsters the weapon.
foot.wheel|partial|OPEN_WHEEL_MENU TOGGLE_HOLSTER|The wheel and weapon draw share Tab. Both retain their native gestures. The split between tap and hold still needs verification.
foot.interact|ref|ENTER CONTEXT PICKUP|Vehicle entry, general interaction, and pickup each use an existing game action. All three use F.
foot.phone|partial|PHONE|The phone is bound to ↑. Its separation from hold-to-scan still needs verification.
foot.scan|shared|PHONE|The phone and scan share ↑. No separate hold-to-scan record was found.
foot.hud|partial|REVEAL_HUD|Reveal HUD is bound to ↓. Its separation from hold-to-open quick navigation still needs verification.
foot.navigate|shared|REVEAL_HUD|Quick navigation shares its key with Reveal HUD. The hold route is unconfirmed.
foot.partner|partial|SHOW_SWITCH_CHARACTER|The character-switch/companion-selection symbol is bound to Z. The partner menu still needs verification in the current mode.
foot.pause|ref|FRONTEND_PAUSE
foot.map|ref|MAP
firearm.fire|ref|ATTACK|Both sources for regular attack use the left mouse button. Firing without aiming still needs an in-game check. Reload uses R separately.
firearm.aim|ref|AIM
firearm.reload|ref|RELOAD
firearm.melee|shared|MELEE_FIRE AIM ATTACK|No native chord for Shift plus both mouse buttons has been confirmed.
melee.strike|ref|MELEE_ATTACK
melee.lock|shared|AIM|Aim shares the right mouse button. The action used by melee lock-on remains unresolved.
melee.dodge|shared|MELEE_BLOCK|Block is bound to Space. Dodge timing and its action are unconfirmed.
melee.grapple|ref|MELEE_GRAPPLE
melee.escape|shared|MELEE_ATTACK ATTACK|Initiating a grapple differs from escaping one. There is no evidence yet that the escape prompt subscribes to the left mouse button.
door.smash|shared|ATTACK MELEE_ATTACK|No separate window-smash action was found. Moving normal attack to C would affect unrelated attacks, and left-click suppression beside the window is unconfirmed.
door.police|unknown||The actions and target physical keys for pulling someone out of a car and resisting arrest are unconfirmed.
item.smoke|shared|CONTEXT CONTEXT_LT CONTEXT_RT|No dedicated route from the smoking prompt to its action has been identified.
item.discard|partial|DROP|The native on-foot drop action uses X. Verify whether the cigarette prompt invokes it.
item.place|partial|CONTEXT_A|Context A is bound to E. Placement availability still needs an in-game check.
item.throw|shared|ATTACK CONTEXT_RT|Regular attack already uses the left mouse button. No route has been confirmed that gives the throw prompt exclusive use of it while available.
item.target_throw|shared|ATTACK CONTEXT_RT|The state split between aimed and ordinary throws and consumption of the left mouse button are unconfirmed.
stranger.aim|shared|AIM CONTEXT_RT|The left-click input for the aim-weapon prompt is shared with regular fire. No dedicated action has been confirmed.
stranger.taunt|shared|INTERACT_LOCKON_NEG INTERACT_NEG CONTEXT_X|Negative interactions have several generic candidates. The link between the specific taunt prompt and X is unconfirmed.
stranger.talk|shared|INTERACT_LOCKON CONTEXT|The right mouse button plus F chord for lock-on conversation is unconfirmed.
shop.deli|partial|CONTEXT_A|Context A is bound to E. The specific deli counter branch still needs verification.
shop.goods|partial|CONTEXT_Y SHOP_BUY|Context Y and Buy are both bound to F. In-world counter interaction and the open shop UI still depend on game state.
shop.back|partial|GAME_MENU_CANCEL FRONTEND_CANCEL|The shared shop UI uses Ctrl for Back. The Back prompt at the in-world counter still needs verification.
shop.gun_catalog|partial|SHOP_BUY|F is bound to the native counter purchase action. Andrew's mission callback still needs runtime verification.
shop.greet|shared|CONTEXT_A INTERACT_LOCKON|No dedicated Space action has been found for the greeting prompt.
shop.gun_back|ref|GAME_MENU_CANCEL FRONTEND_CANCEL|Both the shop page's Back action and its separate Ctrl prompt were read back.
wheel.select|partial|HUD_QUICK_SELECT_RIGHT_AXIS_X HUD_QUICK_SELECT_RIGHT_AXIS_Y RADIAL_MENU_NAV_LR RADIAL_MENU_NAV_UD|The equipment wheel's two continuous axes use accumulated mouse movement. Generic radial navigation retains its original sources because other menus also use it. Which set the current wheel consumes and how it highlights each slot still need in-game verification.
wheel.page|ref|HUD_QUICK_SELECT_NEXT_WHEEL
wheel.next|ref|HUD_QUICK_SELECT_NEXT_ITEM
wheel.prev|ref|HUD_QUICK_SELECT_PREV_ITEM
wheel.use|partial|HUD_QUICK_SELECT_QUICK_USE_RDOWN|Quick Use uses Space. Whether each slot uses, equips, or puts on the selected item still needs verification.
wheel.quick1|ref|HUD_QUICK_SELECT_QUICK_USE_PRIMARY
wheel.quick2|ref|HUD_QUICK_SELECT_QUICK_USE_SECONDARY
wheel.drop|partial|HUD_QUICK_SELECT_QUICK_USE_RRIGHT|G is bound to the wheel's original directional action. Whether the selected item can be dropped is unconfirmed.
wheel.stats|ref|HUD_QUICK_SELECT_TOGGLE_STATS_ALT
wheel.close|partial|OPEN_WHEEL_MENU|Tab opens the wheel. Release-to-close and input consumption order when the menu takes over are unconfirmed.
phone.nav|partial|GAME_MENU_LEFT GAME_MENU_RIGHT GAME_MENU_UP GAME_MENU_DOWN GAME_MENU_LEFT_AXIS_X GAME_MENU_LEFT_AXIS_Y|The arrow keys and both WASD axes are mapped for menu navigation. Focus routing on the phone home screen and inside apps still needs verification.
phone.confirm|partial|GAME_MENU_ACCEPT|The native phone entry subgroup subscribes to this action and reads Space when the phone is recognized. Consumption on individual app pages is unverified.
phone.back|partial|GAME_MENU_CANCEL|The Back action shared by phone entry paths uses Ctrl. Consumption on individual app pages is unverified.
phone.reminder|unknown||The X action for phone reminders is unconfirmed.
scan.walk|partial|MOVE_LEFT_ONLY MOVE_RIGHT_ONLY MOVE_UP_ONLY MOVE_DOWN_ONLY MOVE_LR MOVE_UD|Directional controls for slow walking are mapped. Movement while the scan overlay is open is unconfirmed.
scan.look|partial|LOOK_LR LOOK_UD|Normal look uses relative mouse movement. The scan camera's axes and input priority still need verification.
scan.scan|unknown||A dedicated scan action and its targeting conditions have not been located.
scan.exit|partial|GAME_MENU_CANCEL FRONTEND_CANCEL|The shared menu Back actions use Ctrl. Verify whether the scan overlay consumes them.
map.pan|ref|FRONTEND_MAP_MOVE_LR FRONTEND_MAP_MOVE_UD|The map's independent axes are bound to WASD.
map.nav|ref|MAP_MENU_LEFT MAP_MENU_RIGHT GAME_MENU_UP GAME_MENU_DOWN|Map explicitly subscribes to the four directional actions. All four sources were read back.
map.zoom|unknown||Left and right mouse input for map zoom is unconfirmed.
map.center|ref|MAP_MENU_LS|The stock Map action used Left Stick Press. This matches recorded use and the Shift prompt. It now uses Left Shift.
map.view|ref|MAP_MENU_RS|The stock Map action used Right Stick Press. This matches the recorded middle mouse operation. It now uses the middle mouse button directly.
map.marker|partial|MAP_MENU_OPTION|The map-specific option is bound to X. Verify in-game whether the marker script uses it.
map.destination|partial|MAP_MENU_ACCEPT|MAP_MENU_ACCEPT is bound to Space. Whether the destination interaction consumes it when available is unconfirmed.
map.back|ref|MAP_MENU_CANCEL|The map-specific Cancel action and its Back keycap now both use Ctrl.
pause.nav|ref|FRONTEND_LEFT FRONTEND_RIGHT FRONTEND_UP FRONTEND_DOWN GAME_MENU_LEFT GAME_MENU_RIGHT GAME_MENU_UP GAME_MENU_DOWN
pause.select|ref|GAME_MENU_ACCEPT FRONTEND_ACCEPT|Both native Confirm sources use a shared menu key selection and resolve to Enter on the pause layer.
pause.photo|partial|FRONTEND_X GAME_MENU_EXTRA_OPTION|Both menu option actions use X. The specific Photo Workshop entry point is unconfirmed.
pause.back|ref|GAME_MENU_CANCEL FRONTEND_CANCEL|Both native menu Back actions use Ctrl. Esc remains a separate pause action.
settings.prev|ref|FRONTEND_LB GAME_MENU_TAB_LEFT
settings.next|ref|FRONTEND_RB GAME_MENU_TAB_RIGHT
settings.select|ref|GAME_MENU_ACCEPT FRONTEND_ACCEPT|Both native Confirm actions use Enter on the settings layer.
settings.back|ref|GAME_MENU_CANCEL FRONTEND_CANCEL|Both native menu Back actions use Ctrl.
lock.left|ref|LOCKPICK_LEFT_LR LOCKPICK_LEFT_UD|In the lockpicking context, the horizontal and vertical axes for the left cylinder use D/A and S/W respectively.
lock.right|ref|LOCKPICK_RIGHT_LR LOCKPICK_RIGHT_UD|In the lockpicking context, the horizontal and vertical axes for the right cylinder use mouse X and Y movement respectively.
drive.accelerate|ref|VEH_ACCELERATE VEH_CAR_ACCELERATE
drive.brake|ref|VEH_BRAKE VEH_CAR_BRAKE
drive.steer|ref|VEH_MOVE_LEFT_ONLY VEH_MOVE_RIGHT_ONLY VEH_MOVE_LR|Readback confirms separate A/D actions and the D-minus-A steering axis in the InVehicle subgroup.
drive.handbrake|ref|VEH_HANDBRAKE
drive.headlights|ref|VEH_HEADLIGHT
drive.horn|ref|VEH_HORN
drive.boost|partial|VEH_QUICK_ABILITY_TAP VEH_QUICK_ABILITY_HOLD|Both vehicle quick abilities use Shift. Whether this activates nitrous in specific vehicles is unconfirmed.
drive.wheel|partial|OPEN_WHEEL_MENU VEH_TOGGLE_HOLSTER|The generic wheel uses Tab. Driver selection of this action group and suppression of holstering on hold are unconfirmed.
drive.holster|partial|VEH_TOGGLE_HOLSTER OPEN_WHEEL_MENU|Vehicle holstering uses Tab. The split between hold to open the wheel and tap to holster still needs verification.
drive.door|shared|VEHICLE_MELEE|The stock driving input is shared with vehicle melee. A separate Q binding for the door-open condition is still missing.
drive.partner|partial|SHOW_SWITCH_CHARACTER|The top-level InVehicle list explicitly subscribes to this action, bound to Z. Verify whether the active companion mode opens the intended page.
drive.menu|partial|VEH_OPEN_VEHICLE_MENU|Tap the tilde key to toggle the menu. The radio input is retained on release. Vehicle state and input edges were verified offline. Whether the page stays open still needs an in-game check.
drive.turn_left|ref|VEH_INDICATOR_LEFT
drive.turn_right|ref|VEH_INDICATOR_RIGHT
drive.exit|ref|VEH_EXIT
drive.fire|ref|VEH_ATTACK VEH_CAR_ATTACK
vehicle_menu.prev|partial|HUD_QUICK_SELECT_AUDIO_SELECTION_PREV GAME_MENU_TAB_LEFT|Previous audio source and generic left tab use Q. Events for individual vehicle menu items are unconfirmed.
vehicle_menu.next|partial|HUD_QUICK_SELECT_AUDIO_SELECTION_NEXT GAME_MENU_TAB_RIGHT|Next audio source and generic right tab use E. Events for individual vehicle menu items are unconfirmed.
vehicle_menu.open|shared|FRONTEND_ACCEPT GAME_MENU_ACCEPT|The vehicle menu needs a dedicated Space binding while settings confirmation uses Enter.
bike.pedal|ref|VEH_PUSHBIKE_PEDAL VEH_PUSHBIKE_PEDAL_ALT
bike.brake|ref|VEH_PUSHBIKE_REAR_BRAKE
bike.front_brake|ref|VEH_PUSHBIKE_FRONT_BRAKE
bike.steer|partial|VEH_MOVE_LEFT_ONLY VEH_MOVE_RIGHT_ONLY VEH_MOVE_LR|Separate A/D actions and a signed steering axis are present. Priority between the bicycle substate and generic vehicle steering still needs verification.
bike.sprint|ref|VEH_PUSHBIKE_SPRINT VEH_PUSHBIKE_SPRINT_ALT
bike.jump|ref|VEH_PUSHBIKE_JUMP
bike.bell|ref|VEH_PUSHBIKE_BELL
bike.melee|partial|VEHICLE_MELEE|Vehicle melee is bound to C. Availability still follows the game's vehicle melee substate.
bike.gun|partial|VEH_ATTACK VEH_CAR_ATTACK|Vehicle fire uses the left mouse button. The route used while cycling is unconfirmed.
bike.partner|partial|SHOW_SWITCH_CHARACTER|Character switching uses Z. Whether the bicycle partner menu uses this action is unconfirmed.
bike.wheel|partial|OPEN_WHEEL_MENU VEH_TOGGLE_HOLSTER|Verify that the bicycle state and a hold select the correct action.
bike.holster|partial|VEH_TOGGLE_HOLSTER TOGGLE_HOLSTER|Both holster actions use Tab. Verify that a tap to holster while cycling and a hold to open the wheel are mutually exclusive.
plane.throttle|ref|VEH_FLY_THROTTLE_UP VEH_FLY_THROTTLE_DOWN VEH_PLANE_THROTTLE_UP VEH_PLANE_THROTTLE_DOWN
plane.roll|ref|VEH_FLY_ROLL_LEFT_ONLY VEH_FLY_ROLL_RIGHT_ONLY VEH_PLANE_ROLL_LEFT_ONLY VEH_PLANE_ROLL_RIGHT_ONLY VEH_PLANE_ROLL_LR VEH_FLY_ROLL_LR|Discrete directions and continuous roll use A/D for both plane-specific and generic flight actions.
plane.pitch|ref|VEH_FLY_PITCH_UP_ONLY VEH_FLY_PITCH_DOWN_ONLY VEH_PLANE_PITCH_UP_ONLY VEH_PLANE_PITCH_DOWN_ONLY VEH_FLY_PITCH_UD VEH_PLANE_PITCH_UD|Use Space to pitch up and Ctrl to pitch down. The four discrete directions and two continuous axes across both flight action sets are mapped. Keyboard directions are fixed.
plane.left_yaw|ref|VEH_FLY_YAW_LEFT
plane.right_yaw|ref|VEH_FLY_YAW_RIGHT
plane.gear|unknown||A dedicated aircraft landing gear action is unconfirmed.
plane.fire|ref|VEH_PLANE_ATTACK VEH_FLY_ATTACK
swim.move|ref|MOVE_LEFT_ONLY MOVE_RIGHT_ONLY MOVE_UP_ONLY MOVE_DOWN_ONLY MOVE_LR MOVE_UD|The Swimming subgroup directly references four directions and two continuous movement axes.
swim.fast|ref|SPRINT|Readback confirms the Swimming substate reference to the original action. Shift maps directly to Sprint.
swim.up|ref|DIVE_ASCEND|Swimming references the diving subgroup. Its Actions list explicitly includes Ascend, which uses Space.
swim.down|ref|DIVE|The Swimming dive subgroup explicitly lists Dive, which uses Left Ctrl. Three other references appear in DisallowedActions.
parachute.steer|ref|PARACHUTE_TURN_LEFT_ONLY PARACHUTE_TURN_RIGHT_ONLY PARACHUTE_PITCH_UP_ONLY PARACHUTE_PITCH_DOWN_ONLY PARACHUTE_TURN_LR PARACHUTE_PITCH_UD|Parachute explicitly subscribes to four discrete directions and two continuous axes. All use WASD.
parachute.left|ref|PARACHUTE_BRAKE_LEFT
parachute.right|ref|PARACHUTE_BRAKE_RIGHT
parachute.shoot|ref|PARACHUTE_ATTACK
"""


def lookup_rows():
    result = {}
    for line in ROWS.strip().splitlines():
        item, grade, actions, *note = line.split('|')
        if item in result:
            raise ValueError(f'Duplicate coverage entry {item}')
        result[item] = grade, ['INPUT_' + name for name in actions.split()], ''.join(note)
    return result


def source_codes(chain):
    return [dict(code=hex(code), transform=hex(transform), name=PHYSICAL_NAMES.get(code)) for code, transform in chain]


def read_table(path):
    raw = b''.join(frame for _, _, frame in spans(path))
    return ActionTable(raw), hashlib.sha256(raw).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('inventory', 'source', 'candidate', 'output'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    inventory = json.loads(args.inventory.read_text(encoding='utf-8'))['bindings']
    choices = lookup_rows()
    if len(inventory) != len(choices) or {i['id'] for i in inventory} != choices.keys():
        raise ValueError('The action inventory and coverage rows differ')
    names = {'INPUT_' + name for name in COMMANDS}
    for _, actions, _ in choices.values():
        names.update(actions)
    symbols = {joaat(name): name for name in names}
    source, before_digest = read_table(args.source)
    candidate, after_digest = read_table(args.candidate)
    selected = candidate.selected_actions()
    if source.selected_actions() != selected or len(selected)*12 != len(source.blocks[21]):
        raise ValueError('Native layouts or group membership changed')
    tables = [(table, table.dictionary(6), table.dictionary(2)) for table in (source, candidate)]
    actions = defaultdict(list)
    physical = defaultdict(set)
    for off, layouts in sorted(selected.items()):
        action, mode = (u32(candidate.blocks[21], off + d) for d in (0, 4))
        if action not in symbols:
            continue
        chains = [table.chain(u32(table.blocks[21], off+8), logical, hardware) for table, logical, hardware in tables]
        name = symbols[action]
        changed = chains[0] != chains[1]
        actions[name].append(dict(offset=hex(off), action_hash=hex(action), gesture_hash=hex(mode),
            written=changed, before=source_codes(chains[0]), after=source_codes(chains[1]),
            possible_layout_groups={k:sorted(map(hex,v)) for k,v in layouts.items()}))
        if changed:
            for code, _ in chains[1]:
                physical[code].add(name)
    report = []
    for item in inventory:
        grade, related, note = choices[item['id']]
        rows = {name: actions[name] for name in related if actions[name]}
        written = [name for name, records in rows.items() if all(r['written'] for r in records)]
        if grade == 'ref' and (not related or set(written) != set(related)):
            raise ValueError(f"Direct row lacks complete physical source rewrites: {item['id']}")
        report.append({**{k:item[k] for k in ('id','context','action','physical','gesture','condition')},
            'grade':grade, 'note':note or 'All matching records for the named native action contain the requested physical source.',
            'written_actions':written,'action_records':list(rows),'unmatched_symbols':[n for n in related if n not in rows]})
    result = dict(grades={'ref':'Named native action and source read back','partial':'Partial readback. Branch, alias, or gesture evidence is missing',
        'shared':'State-specific route unconfirmed. An action or key is shared','unknown':'No rewritten source matches the request'},
        verification='Offline readback. Layouts and action groups show possible associations. Simultaneous activation and in-game behavior remain unverified.',
        source_psin=before_digest,candidate_psin=after_digest,all_action_records=len(selected),
        counts=Counter(r['grade'] for r in report),rows=report,action_records={k:v for k,v in sorted(actions.items()) if v},
        repeated_physical_sources={PHYSICAL_NAMES[k]:sorted(v) for k,v in sorted(physical.items()) if len(v)>1})
    args.output.write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(len(report), result['counts'], 'native actions referenced', len(result['action_records']))


if __name__ == '__main__':
    main()
