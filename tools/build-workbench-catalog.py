"""Join a local reviewed TSV with physical sources from the candidate profile.

The input columns are action hash, display name, and category. Supply English
names for the local rows. Known legacy categories are mapped to the exact Rust
workbench names. The output adds a fourth column for the displayed keycaps.
"""
from pathlib import Path
import sys
from native_action_archive import ActionTable, action_hash, spans, u32
from workbench_categories import ON_FOOT, PASSENGER, ROAD, english_category

KEYS = {**dict(zip(range(0x30,0x3a), '0123456789')), **dict(zip(range(0x41,0x5b),'ABCDEFGHIJKLMNOPQRSTUVWXYZ')), **{
    8:'Backspace',9:'Tab',13:'Enter',27:'Esc',32:'Space',0x2e:'Delete',
    0x25:'Left',0x26:'Up',0x27:'Right',0x28:'Down',0xa0:'Shift',0xa1:'Shift',
    0xa2:'Ctrl',0xa3:'Ctrl',0xa4:'Alt',0xa5:'Alt',0xc0:'`',0xdb:'[',0xdd:']',
    0x1000:'Mouse1',0x1001:'Mouse2',0x1002:'Mouse3',0x1003:'Mouse4',0x1004:'Mouse5',
    0x1008:'Wheel Up',0x1009:'Wheel Down',0x100a:'Mouse X',0x100b:'Mouse Y',
    0x2004:'A/D',0x2005:'W/S',0x2006:'Ctrl+Space',0x2008:'Ctrl',
    0x2009:'Mouse X',0x200a:'Mouse Y',0x200b:'`',0x200c:'Tab',
    0x2010:'Mouse1',0x2011:'F',0x2012:'F',0x2016:'I',0x2017:'W',0x2018:'S',0x2019:'Space',0x201a:'Ctrl',
}}
# The original controller labels are from the local input-source audit. These are never shown as PC keys.
PAD = dict(enumerate(('Up','Right','Down','Left','Y','B','A','X','LB','LT','LS','RB','RT','RS','View','Menu','LX','LY','RX','RY'),0x3000))
ROAD_ACTIONS = {
    'INPUT_VEH_CAR_ACCELERATE':'Accelerate', 'INPUT_VEH_CAR_BRAKE':'Brake / Reverse', 'INPUT_VEH_HANDBRAKE':'Handbrake',
    'INPUT_VEH_HORN':'Horn', 'INPUT_VEH_MOVE_LR':'Steer Left / Right', 'INPUT_VEH_HEADLIGHT':'Headlights',
    'INPUT_VEH_INDICATOR_LEFT':'Left Turn Signal', 'INPUT_VEH_INDICATOR_RIGHT':'Right Turn Signal', 'INPUT_VEH_OPEN_VEHICLE_MENU':'Vehicle Menu',
}
NATIVE = {'INPUT_CONTEXT':('General Interaction',ON_FOOT), 'INPUT_AMBIENT_INSPECT':('Inspect',ON_FOOT),
          'INPUT_ENTER':('Enter Vehicle',PASSENGER), 'INPUT_VEH_EXIT':('Exit Vehicle',PASSENGER)}
base, archive, out = map(Path,sys.argv[1:])
table=ActionTable(b''.join(raw for _,_,raw in spans(archive)))
physical, logical = table.dictionary(2), table.dictionary(6)
keyboard, gamepad = {}, {}
for at, layouts in table.selected_actions().items():
    if 'standard' not in layouts: continue
    action = u32(table.blocks[21],at)
    chain=table.chain(u32(table.blocks[21],at+8),logical,physical)
    if not chain: continue
    if all(c in KEYS and (flag == 0 or c in (0x2004,0x2005) and flag == 2) for c,flag in chain):
        cap='+'.join(dict.fromkeys(KEYS[c] for c,_ in chain))
        keyboard.setdefault(action,{})[cap]=None
    if all(c in PAD for c,_ in chain):
        cap='Pad '+'+'.join(dict.fromkeys(PAD[c] for c,_ in chain))
        gamepad.setdefault(action,{})[cap]=None
reviewed={}
for line in base.read_text(encoding='utf-8-sig').splitlines():
    hash_s, title, category = line.split('\t')
    reviewed[int(hash_s, 16)] = (title, english_category(category))
assert len(reviewed)==426
rows=dict(reviewed)
for token,(title,category) in {**NATIVE,**{name: (title, ROAD) for name, title in ROAD_ACTIONS.items()}}.items():
    h=action_hash(token)
    assert h in keyboard, (token, f'{h:08x}')
    rows[h]=(title,category)
lines=[]
for h,(title,category) in sorted(rows.items()):
    caps=list(keyboard.get(h,gamepad.get(h,())))[:8]
    lines.append(f'{h:08x}\t{title}\t{category}\t{"|".join(caps)}\n')
out.write_text(''.join(lines),encoding='utf-8')
print('Reviewed:',len(reviewed),'workbench items:',len(rows),'with PC sources:',sum(h in keyboard for h in rows),'controller reference only:',sum(h in gamepad and h not in keyboard for h in rows))
print('Enter hash:',hex(action_hash('INPUT_ENTER')))
