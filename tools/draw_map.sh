#!/bin/bash
# Draws docs/environment/map.jpg: tools/draw_map.sh
#
# The land comes from the height function of the game (test `look_at_the_map`), the ways and names are added here with
# ImageMagick. The places are those of src/terrain.rs, src/landmarks.rs, src/scenery.rs, src/flight.rs and src/encounter.rs.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --locked look_at_the_map -- --ignored --nocapture | grep -vE '^$|running|test '

draw=()
# x and z in metres to pixels, 24 m each
px() { awk -v v="$1" 'BEGIN { printf "%.0f", (v + 12288) / 24 }'; }
at() { echo "$(px "$1"),$(px "$2")"; }
way() { # COLOUR X Z X Z ...
    local points="" color=$1; shift
    while (($#)); do points+="$(at "$1" "$2") "; shift 2; done
    draw+=(-fill none -stroke '#00000066' -strokewidth 5 -draw "polyline $points")
    draw+=(-stroke "$color" -strokewidth 2.5 -draw "polyline $points")
}
circle() { # COLOUR X Z RADIUS
    draw+=(-fill none -stroke "$1" -strokewidth 2 -draw "circle $(at "$2" "$3") $(at "$(($2 + $4))" "$3")")
}
name() { # X Z TEXT, a dot and its name to the right
    draw+=(-fill white -stroke black -strokewidth 1 -draw "circle $(at "$1" "$2") $(at "$(($1 + 90))" "$2")")
    local spot=(-annotate "+$(($(px "$1") + 8))+$(($(px "$2") + 5))" "$3")
    draw+=(-stroke '#000000b0' -strokewidth 4 "${spot[@]}" -stroke none "${spot[@]}")
}

circle '#ff9a1f' 0 0 11200
way '#ffffff' -1385 5700 -1385 3800 -1400 1900
way '#ffe94d' -1400 1900 -1500 -900 -2700 -2700 -1700 -4500 -3000 -6300 -1900 -8200 200 -9200 2400 -8500 3500 -6700 \
    5300 -5100 4500 -3100 5400 -1300
way '#7df0ff' -2700 -2700 -4600 -3500 -6000 -2300 -7300 -300 -7600 1900
way '#303030' 325 -750 2675 -1250
circle '#ffffff' -600 4100 900
name -1385 5700 "start"
name -1385 -100 "enemies"
name -600 4100 "carrier"
name 900 3300 "lighthouse"
name 1500 -1000 "airfield"
name 4050 -120 "town and harbour"
name 4280 -2080 "station"
name -6350 1650 "sea arch"
name -450 -420 "village"
name 2650 4050 "island village"
name 4750 -3150 "valley village"
name -4000 4290 "west village"
name 200 -9200 "pass"
name -4600 -3500 "side arm"
name 5300 5600 "east island"
draw+=(-stroke '#000000b0' -strokewidth 4 -annotate +330+36 "orange: the autopilot turns back" -stroke none
    -annotate +330+36 "orange: the autopilot turns back")
mkdir -p docs/environment
magick screenshots/map.png -font assets/fonts/B612Mono-Bold.ttf -pointsize 17 "${draw[@]}" -strip -quality 86 docs/environment/map.jpg
