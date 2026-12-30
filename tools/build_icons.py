"""Packs SVG path data from the Phosphor Icons library (MIT) into compact text files.
usage: build_icons.py <phosphor assets dir>"""
import re,sys,os
A=sys.argv[1]
def paths(style,n):
    f=f'{A}/{style}/{n}{"" if style=="regular" else "-"+style}.svg'
    s=open(f).read(); a=b=''
    for p in re.findall(r'<path[^>]*>',s):
        d=re.search(r' d="([^"]+)"',p)[1]
        if 'opacity' in p: b+=d
        else: a+=d
    return a,b
UI="""house images image images-square users users-three user user-circle user-plus user-focus baby book-open book-open-text magic-wand sparkle
pencil-simple pencil-ruler export gear-six key plus plus-circle x check check-circle warning warning-circle info trash copy folder-open folder-plus folder-simple
floppy-disk arrow-u-up-left arrow-u-up-right caret-left caret-right caret-down caret-up arrow-right arrow-left magnifying-glass magnifying-glass-plus magnifying-glass-minus
star heart eye eye-closed eye-slash smiley smiley-sad smiley-meh drop-half funnel sort-ascending squares-four layout palette text-t text-aa text-b text-align-center text-align-right text-align-left
sticker flower stack arrow-line-up arrow-line-down flip-horizontal arrows-out arrows-in crop swap shuffle lock-simple lock-simple-open file-pdf file-image printer
paint-brush-broad paint-bucket sliders-horizontal globe-simple shield-check cloud-slash cpu lightning play calendar-blank clock dots-three list arrows-merge
hand-pointing thumbs-up thumbs-down camera frame-corners rectangle circle arrows-clockwise link-simple question chat-circle-dots sun moon download-simple upload-simple rows columns selection-all
arrow-counter-clockwise map-pin crown tree cake notebook minus magnet-straight clipboard-text scissors""".split()
with open('app/assets/icons.txt','w') as f:
    for n in UI:
        r,_=paths('regular',n); a,b=paths('duotone',n); fl,_=paths('fill',n)
        # duotone foreground equals the regular outline for almost every icon
        f.write('|'.join([n,r,b,fl])+'\n')
CAT={'baby':'baby baby-carriage balloon bathtub rabbit moon-stars cloud-moon footprints lego sock hoodie rainbow',
'banners':'flag-banner flag-banner-fold flag-pennant bookmark-simple seal medal ticket tag scroll note signpost certificate',
'flowers':'flower flower-lotus flower-tulip potted-plant plant leaf clover butterfly grains',
'food':'cake cookie cherries orange orange-slice bread carrot cheese ice-cream popsicle pizza egg avocado coffee popcorn pepper bowl-steam fork-knife',
'frames':'frame-corners corners-out selection polygon hexagon circle-dashed rectangle-dashed octagon',
'garden':'tree tree-evergreen park shovel bird butterfly potted-plant drop-simple island rabbit picnic-table',
'music':'music-note music-notes music-notes-simple piano-keys guitar microphone microphone-stage headphones metronome',
'nature':'mountains sun sun-horizon cloud cloud-sun wind waves tree-palm fire campfire drop leaf rainbow-cloud planet',
'ornaments':'sparkle star-four star asterisk diamond diamonds-four crown crown-simple flower-lotus shapes infinity snowflake',
'party':'confetti balloon gift cake cheers sparkle bell medal trophy shooting-star magic-wand',
'pets':'dog cat fish rabbit bird paw-print horse cow bone',
'school':'backpack book book-open books pencil pencil-ruler graduation-cap chalkboard-teacher globe-stand notebook paint-brush puzzle-piece scissors ruler exam student',
'seasons':'sun snowflake umbrella leaf cloud-rain cloud-snow flower-tulip tree-evergreen beach-ball sunglasses thermometer-cold beanie',
'shapes':'heart star star-four star-of-david circle triangle hexagon pentagon diamond drop cloud lightning',
'sports':'basketball soccer-ball bicycle tennis-ball ping-pong sneaker-move trophy medal swimming-pool person-simple-hike person-simple-run whistle',
'travel':'airplane-tilt train bus car boat sailboat suitcase-rolling map-trifold compass map-pin tent camera globe-hemisphere-east binoculars lighthouse road-horizon cable-car',
'vintage':'feather pen-nib envelope-simple hourglass key clock pocket-watch watch camera scroll lamp stamp gramophone eyeglasses newspaper',
'judaica':'star-of-david synagogue flame scroll book-open-text candle hands-clapping house-line crown wine tree-palm'}
n=0
with open('app/assets/decor.txt','w') as f:
    for c,l in CAT.items():
        for x in l.split():
            if not os.path.exists(f'{A}/fill/{x}-fill.svg'): continue
            a,b=paths('duotone',x); fl,_=paths('fill',x); f.write('|'.join([c,x,a,b,fl])+'\n'); n+=1
print(n,os.path.getsize('app/assets/icons.txt'),os.path.getsize('app/assets/decor.txt'))
