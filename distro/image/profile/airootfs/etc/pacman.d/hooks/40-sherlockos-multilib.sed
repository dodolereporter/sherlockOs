# remove from airootfs!
# Read by 40-sherlockos-multilib.hook: the two lines of [multilib] uncommented.
/^#\[multilib\]$/{
s/^#//
n
s/^#Include/Include/
}
