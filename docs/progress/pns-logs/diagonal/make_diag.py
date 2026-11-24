import re
import shutil

SRC = 'D:/kelvin/ref/kicad/qa/data/pcbnew/diff_pair_uncoupled_tuning_drc'
import sys
OUT = 'C:/kelvin-build/tmp-checks/pns-logs/src/' + sys.argv[1]
END_Y = float(sys.argv[2])
text = open(SRC + '.kicad_pcb', encoding='utf8').read()
header = text[:text.index('\n\t(footprint ')]


def footprint(index, x, y, net):
    return (
        '\n\t(footprint "P"'
        '\n\t\t(layer "F.Cu")'
        '\n\t\t(uuid "dddddddd-0000-4000-8000-00000000000%d")'
        '\n\t\t(at %s %s)'
        '\n\t\t(property "Reference" "P%d"'
        '\n\t\t\t(at 0 -2 0)'
        '\n\t\t\t(layer "F.Fab")'
        '\n\t\t\t(uuid "dddddddd-0000-4000-8000-00000000010%d")'
        '\n\t\t\t(effects'
        '\n\t\t\t\t(font'
        '\n\t\t\t\t\t(size 1 1)'
        '\n\t\t\t\t\t(thickness 0.15)'
        '\n\t\t\t\t)'
        '\n\t\t\t)'
        '\n\t\t)'
        '\n\t\t(pad "1" smd rect'
        '\n\t\t\t(at 0 0)'
        '\n\t\t\t(size 0.6 0.6)'
        '\n\t\t\t(layers "F.Cu")'
        '\n\t\t\t(net "%s")'
        '\n\t\t\t(uuid "dddddddd-0000-4000-8000-00000000030%d")'
        '\n\t\t)'
        '\n\t)'
    ) % (index, x, y, index, index, net, index)


body = (
    footprint(1, 10, 10, 'CLK_P')
    + footprint(2, 10, 10.8, 'CLK_N')
    + footprint(3, 30, END_Y, 'CLK_P')
    + footprint(4, 30, END_Y + 0.8, 'CLK_N')
)
open(OUT + '.kicad_pcb', 'w', encoding='utf8', newline='\n').write(header + body + '\n)\n')
shutil.copy(SRC + '.kicad_pro', OUT + '.kicad_pro')
print(len(header), 'header bytes written')
