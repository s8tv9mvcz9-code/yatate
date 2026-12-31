# ウィキペディアから表を作り直す（四コアで約三十分・空き 15GB・記憶 8GB）。使ひ方: tsukuru.sh 矢立の倉 aozora.arpa 作業場
# aozora.arpa は枝 data/aozora-arpa の aozora.arpa.gz を解いた物
set -e; G=$1; AO=$2; W=$3; H=$(cd "$(dirname "$0")" && pwd); D=20261201; mkdir -p $W; cd $W; J=$G/core/data/azookey/jisho.tsv
for f in bun kazoe maze; do rustc --edition 2021 -O -C target-cpu=native $H/$f.rs -o $f; done
curl -sS https://dumps.wikimedia.org/jawiki/$D/jawiki-$D-sha1sums.txt | grep -E 'pages-articles[0-9]\.xml' > sha1.txt
cut -c43- sha1.txt | xargs -P2 -I{} curl -sS --retry 5 -C - -O https://dumps.wikimedia.org/jawiki/$D/{}; sha1sum -c sha1.txt
# 文と、見出し・箇条書きの句
# 重なる文は一つの檔の中でだけ除く
cut -c43- sha1.txt | xargs -P4 -I{} sh -c 'bzip2 -dc {} | ./bun > {}.bun; bzip2 -dc {} | ./bun ku > {}.ku'
K="--moto $AO --jisho $J"; ./kazoe x $K --shimau bun3 *.bun; ./kazoe x $K --shimau ku3 *.ku
./kazoe wiki.arpa $K --kn 2 --min1 5 --min2 4 --min3 4 --yobu bun3,ku3
# 變換が候補に出し得る語だけの一覧 → 青空と混ぜて刈る（青空の重み 0.4、青空でよく見た語の後は 0.93 迄）
python3 -I $H/yurusu_go.py $G $AO wiki.arpa > yurusu.txt
A2=0.93 KA=10000 ./maze $AO wiki.arpa $J ima 0.4 10.2 1 j yurusu.txt 0.05   # → ima_0.4_10.2.bin
