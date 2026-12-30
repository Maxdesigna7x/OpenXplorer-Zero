"""Compare rendered screenshots without altering them. Run after ./verify."""
from pathlib import Path
from PIL import Image
base=Path(__file__).resolve().parents[1]
for f in (base/'results').glob('*.png'):
    with Image.open(f) as im:
        print(f.name, im.size)
        im.verify()
for name in ['zero','grid','light']:
    a,b=[Image.open(root/'results'/f'{name}.png').convert('RGB') for root in [base.parent/'OpenXplorer-Zero-anterior',base]]
    assert a.size==b.size
    different=sum(x!=y for x,y in zip(a.get_flattened_data(),b.get_flattened_data()))
    print(f'{name} · {different} píxeles distintos de {a.width*a.height} ({100*different/(a.width*a.height):.3f} %)')
