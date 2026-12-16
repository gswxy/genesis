#!/bin/bash
# For two mounted Btrfs filesystems. Install as an administrator-owned file.
# See RECOVERY.md for the requirements of the trusted environment file.
set -euo pipefail
umask 077
export PATH=/usr/sbin:/usr/bin:/sbin:/bin LC_ALL=C
base=${GENESIS_BASE:?}
dst=${GENESIS_SECONDARY:?}
uid=${GENESIS_UID:?}
gid=${GENESIS_GID:?}
binary=${GENESIS_BINARY_SHA256:?}
[[ $uid =~ ^[1-9][0-9]*$ && $gid =~ ^[1-9][0-9]*$ && $binary =~ ^[0-9a-f]{64}$ ]]
as_owner() { setpriv --reuid="$uid" --regid="$gid" --clear-groups --no-new-privs "$@"; }
for dir in "$base" "$base/vault" "$base/mirrors" "$base/services" "$base/reports" "$dst" "$dst/images" "$dst/versions" "$dst/proofs"; do
    [[ -d "$dir" && "$(realpath -e "$dir")" == "$dir" && "$(stat -f -c %T "$dir")" == btrfs ]]
done
[[ "$(findmnt -n -o MAJ:MIN -T "$base")" != "$(findmnt -n -o MAJ:MIN -T "$dst")" ]]
[[ "$(df -Pk "$dst"|awk 'NR==2{print $4}')" -gt 10485760 ]]
cd "$base"
as_owner test -s vault/world-id
as_owner test -s vault/timeline.sqlite
[[ ! -e vault/halt.json && ! -e vault/isolated-reconstruction.json ]]
[[ $(as_owner sha256sum services/genesis | cut -d' ' -f1) == "$binary" ]]
exec 9>"/run/lock/genesis-${binary:0:12}.lock"
flock -n 9
stamp=$(date -u +%Y%m%dT%H%M%S)
snap="save-$stamp"
from="$base/mirrors/$snap"
to="$dst/images/$snap"
check="$dst/restore-$stamp"
[[ ! -e "$from" && ! -e "$to" && ! -e "$check" ]]
ro_volume() {
    [[ ! -L "$1" && -d "$1" && "$(realpath -e "$1")" == "$1" && "$(btrfs property get -ts "$1" ro)" == ro=true ]]
}
parent=()
# Only use a previous pair that passed restoration. A failed send leaves
# its evidence in place and cannot be promoted into the parent set.
while read -r old; do
    [[ "$old" =~ ^save-[0-9]{8}T[0-9]{6}$ ]] || continue
    if [[ -s "$dst/proofs/$old.json" ]] && ro_volume "$base/mirrors/$old" && ro_volume "$dst/images/$old"; then
        parent=(-p "$base/mirrors/$old")
        break
    fi
done < <(find "$base/mirrors" -maxdepth 1 -type d -printf '%f\n' | sort -r)
btrfs subvolume snapshot -r "$base/vault" "$from"
ro_volume "$from"
btrfs send "${parent[@]}" "$from" | btrfs receive "$dst/images"
ro_volume "$to"
btrfs filesystem sync "$dst"
as_owner cmp "$to/world-id" vault/world-id
btrfs subvolume snapshot "$to" "$check"
test ! -L "$check"
mode=audit-tip
if [[ ${GENESIS_AUDIT:-auto} == full || $(date -u +%d%H) == 0101 || ${#parent[@]} == 0 ]]; then mode=verify; fi
report=$(as_owner services/genesis "$mode" "$check")
as_owner /usr/bin/python3 -I - "$dst" "$snap" "$binary" "$mode" "$report" <<'PY'
from pathlib import Path
import sys,os,json,hashlib,time,shutil
dst,snap,sha,mode,report = sys.argv[1:]
dst=Path(dst)
info=json.loads(report)
if (info['id']!=Path('vault/world-id').read_text() or info['residuals']!=[0,0]
        or len(info['hash'])!=64):
    raise SystemExit("restored state failed identity or budget checks")
receipt={k:info[k] for k in ('tick','id','hash','chain','checkpoint')}
receipt.update(versionSha256=sha,verifiedMs=time.time_ns()//1000000,mode=mode,archive=snap)
path=dst/'versions'/sha
if not path.exists():
    with path.open('xb') as target, open('services/genesis','rb') as original:
        shutil.copyfileobj(original,target)
        os.fsync(target.fileno())
    path.chmod(0o500)
if hashlib.sha256(path.read_bytes()).hexdigest()!=sha:
    raise SystemExit("version archive digest")
for final in (dst/'proofs'/(snap+'.json'),Path('reports/backup.json')):
    tmp=final.with_name('.tmp-'+snap)
    with tmp.open('x') as out:
        json.dump(receipt,out,sort_keys=True)
        out.flush()
        os.fsync(out.fileno())
    tmp.replace(final)
    directory=os.open(final.parent,os.O_DIRECTORY|os.O_RDONLY)
    os.fsync(directory)
    os.close(directory)
print(json.dumps(receipt))
PY
# The disposable restore is the only writable snapshot removed here.
[[ "$(realpath -e "$check")" == "$check" && ! -L "$check" ]]
btrfs subvolume delete "$check"
# Keep the latest two verified source parents, 48 target generations,
# 31 daily, 24 monthly and one annual copy. Never expire failed evidence.
for dir in "$base/mirrors" "$dst/images"; do
  declare -A kept=()
  n=0
  while read -r old; do
    [[ "$old" =~ ^save-[0-9]{8}T[0-9]{6}$ && -s "$dst/proofs/$old.json" ]] || continue
    ((++n))
    if [[ $dir == "$base/mirrors" ]]; then
        if ((n<=2)); then continue; fi
    else
        age=$(( $(date -u +%s) - $(date -u -d "${old:5:8} ${old:14:2}:${old:16:2}:${old:18:2}" +%s) ))
        if ((age<0)); then exit 1; fi
        if ((n<=48)); then continue; fi
        if ((age<31*86400)); then bucket=${old:5:8}
        elif ((age<731*86400)); then bucket=${old:5:6}
        else bucket=${old:5:4}; fi
        if [[ -z ${kept[$bucket]+x} ]]; then kept[$bucket]=1;continue;fi
    fi
    ro_volume "$dir/$old"
    btrfs subvolume delete "$dir/$old"
  done < <(find "$dir" -maxdepth 1 -type d -printf '%f\n' | sort -r)
  unset kept
done
