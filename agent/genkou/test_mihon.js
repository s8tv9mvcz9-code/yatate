// 五項補題の一節。試驗と檢査の見本で、頁には載せない。變數はイロハ。
const zu = String.raw`\begin{CD} イ_1 @>ヘ_1>> イ_2 @>ヘ_2>> イ_3 @>ヘ_3>> イ_4 @>ヘ_4>> イ_5 \\ @V{ト_1}VV @V{ト_2}VV @V{ト_3}VV @V{ト_4}VV @V{ト_5}VV \\ ロ_1 @>>チ_1> ロ_2 @>>チ_2> ロ_3 @>>チ_3> ロ_4 @>>チ_4> ロ_5 \end{CD}`;
export const MIHON = { dai: "五項補題", zu, bun: String.raw`［＃「完全列」は大見出し］
［＃定義「完全」（kanzen）］加群の寫し［＃数式「ヘ\colon イ\to ロ」］と［＃数式「ト\colon ロ\to ハ」］が［＃数式「\operatorname{im}ヘ=\ker ト」］を滿たす時、［＃数式「ロ」］に於て完全なりと云ふ。
［＃補題「四項補題」（yonkou）］下の圖式の兩の列が完全で、［＃数式「ト_2」］と［＃数式「ト_4」］が單射、［＃数式「ト_1」］が全射ならば、［＃数式「ト_3」］は單射なり。
［＃補題「五項補題」（gokou）］可換圖式
［＃続き］［＃数式「`.replace("［＃「完全列」は", "完全列［＃「完全列」は") + zu + String.raw`」］
［＃続き］の兩の列が完全で、［＃数式「ト_1,ト_2,ト_4,ト_5」］が同型ならば、［＃数式「ト_3」］も同型なり。
［＃證明（shou）］［＃参照「yonkou」］に依り［＃数式「ト_3」］は單射なり。全射なるを示すに、［＃数式「ハ\in ロ_3」］を取る。［＃数式「ト_4」］は全射なれば、［＃数式「ト_4(イ)=チ_3(ハ)」］なる［＃数式「イ\in イ_4」］在り。
［＃続き］［＃数式「ト_5(ヘ_4(イ))=チ_4(ト_4(イ))=チ_4(チ_3(ハ))=0」］
［＃続き］にして［＃数式「ト_5」］は單射なれば［＃数式「イ\in\ker ヘ_4=\operatorname{im}ヘ_3」］、以下［＃参照「kanzen」］を繰り返し用ゐる。
加群の列の指標は［＃参照「gokou」］の記法で［＃数式「ホ=\sum_{ヌ=1}^{5}(-1)^ヌ\frac{ニ_ヌ}{ヌ+1}」］とも書く。
` };

/** 見本。肩の番號は ^{(ヌ)}。a_{i}_{j} の樣な重ね添字は TeX では誤りなので、試す時は間に {} を補ふ（八式） */
export const SHIKI42 = String.raw`(a+b)c
x_{n+1}=x_{n}+d
F_{n}=F_{n-1}+F_{n-2}
a_{i}_{j}=-a_{j}_{i}
v^{(i)}+w^{(i)}
T^{(i)}^{(j)}^{(k)}
T^{(i)}_{j}^{(k)}
R^{(i)}_{j}_{k}_{l}+R^{(i)}_{k}_{l}_{j}+R^{(i)}_{l}_{j}_{k}=0
x_{1}^{2}+x_{2}^{2}+x_{3}^{2}
(v^{(i)})^{2}
x_{i}^{n_{i}}
a^{b^{c}}
x_{i_{k}}
a_{n_{k+1}}-a_{n_{k}+1}
\sum_{i=1}^{n}(i^{2})=\frac{n(n+1)(2n+1)}{6}
\sum_{i=1}^{m}(\sum_{j=1}^{n}(a_{i}_{j}x_{i}y_{j}))
(a+b)^{n}=\sum_{k=0}^{n}(\frac{n!}{k!(n-k)!}a^{n-k}b^{k})
\prod_{i=1}^{n}(\prod_{j=1}^{i-1}(x_{i}-x_{j}))
\int_{a}^{b}(f(x))dx=F(b)-F(a)
\int_{0}^{\infty}(e^{-ax^{2}})dx=\frac{1}{2}\sqrt{\frac{\pi}{a}}
\int_{0}^{1}(\int_{0}^{x}(f(x-y)g(y))dy)dx
\frac{d}{dx}(f(x)g(x))
\frac{d^{2}}{dt^{2}}(x)+\omega^{2}x=0
\frac{\partial^{2}}{\partial t^{2}}(u)=c^{2}(\frac{\partial^{2}}{\partial x^{2}}(u)+\frac{\partial^{2}}{\partial y^{2}}(u))
\frac{\partial^{2}}{\partial x_{i}\partial x_{j}}(f(x))
c_{i}_{j}=\sum_{k=1}^{n}(a_{i}_{k}b_{k}_{j})
(AB)^{\top}=B^{\top}A^{\top}
v_{i}=g_{i}_{j}v^{(j)}
\Gamma^{(i)}_{j}_{k}=\frac{1}{2}g^{(i)}^{(l)}(\partial_{j}(g_{l}_{k})+\partial_{k}(g_{l}_{j})-\partial_{l}(g_{j}_{k}))
\sigma=\sqrt{\frac{1}{n}\sum_{i=1}^{n}((x_{i}-\bar{x})^{2})}
a_{i}+(c+(b_{j}-x))
c+(x(a_{k}a_{j}))
\frac{b}{\frac{(\sqrt{c^{(j)}})b}{x}}
\sqrt{(b+x)+(\frac{c}{y+x})}
(a_{j}+x^{(i)})(\frac{\sqrt{y+(\sqrt{y^{(j)}})}}{(c+y^{(j)})^{2}})
\frac{x-c}{x^{(i)}+((a+b^{(i)})+((a^{(j)}-b)+x))}
(\frac{y+((\frac{b+y}{y^{(k)}})+y_{j})}{c^{3}})((x^{(k)}+(a_{k}+y^{(k)}))^{2})
y_{j}((yx)-((y_{k}+c)+(\frac{(y+x)-x_{j}}{y+b})))
\sqrt{\frac{x^{(k)}}{\sqrt{c+((\sqrt{b+y_{i}})+x_{i})}}}
((cb)+x)-((\frac{(\frac{a}{a})c^{(k)}}{\frac{b+(c_{j}^{2})}{a}})(\sqrt{(((x^{(i)}a)^{3})c)+a_{k}}))
\frac{b-(c+b^{(i)})}{(\sqrt{\sqrt{\sqrt{y(\frac{c}{c^{(i)}})}}})-((((x^{2})((\frac{b^{(i)}}{c_{j}})-a))+(b_{k}+(x+x)))+((\sqrt{((c-b_{j})^{2})^{3}})(c_{j}-x)))}
x^{(j)}+(((\sqrt{\sqrt{((xa)a)-(\sqrt{c})}})+(\frac{b}{(a^{(j)}+y)^{2}}))(\frac{a}{b^{(j)}}))`.split("\n");
/** 中括弧の外で同じ側の添字が續く所に {} を補ふ */
export function oginau(t) {
  let out = "", mita = "";
  for (let i = 0; i < t.length;) {
    const m = /^([_^])(\{(?:[^{}]|\{(?:[^{}]|\{[^{}]*\})*\})*\})/.exec(t.slice(i));
    if (!m) { mita = ""; out += t[i++]; continue; }
    if (mita.includes(m[1])) { out += "{}"; mita = ""; }
    mita += m[1]; out += m[1] + "{" + oginau(m[2].slice(1, -1)) + "}"; i += m[0].length;
  }
  return out;
}

// 數學書によく出る式 — 大學院までの集合論理・代數・解析の本から、書き方の違ふ物を一つづつ
const R = String.raw;
export const HON = {
  // 人の書いた TeX に出る書き方の違ひ（大きさを決めた縱線・文の中の式・\mathop・二字の書體）
  // 圍み・下の線・狀態の括弧・大小の略
  圍みと括弧: [R`\boxed{E=mc^2}`, R`\boxed{\frac{a}{b}}^2`, R`\underline{M}`, R`\overline{\underline{M}}`, R`|\psi\rangle`, R`\langle\phi|`, R`|\psi\rangle\langle\phi|`, R`|\psi\rangle_A\otimes|0\rangle`, R`\langle\phi|\psi\rangle`, R`\langle\phi|A|\psi\rangle`, R`x\lesssim y`, R`x\gtrsim y`, R`f\asymp g`, R`\pi\doteq 3`, R`\lim_{x\downarrow 0}f(x)`, R`x\uparrow a`, R`A\rightrightarrows B`, R`\acute{x}+\grave{y}`],
  // 前に付く番號（{}_2F_1 は HON の終りに）
  前の番號: [R`{}_RN`, R`M_R\otimes_R{}_RN`, R`{}_nC_r`, R`\sum_{r=0}^{n}{}_nC_r x^r`, R`{}_n\mathrm{C}_r+{}_n\mathrm{C}_{r+1}`, R`{}_RM\to{}_RN`, R`2{}_nC_r`],
  書き方: [R`\bigl\| x \bigr\|_2`, R`\left\{ y \,\middle|\, y>1 \right\}`, R`\Bigl|\sum_i a_i\Bigr|`, R`\pmb{x}+\bm{y}`, R`\text{$x$ は偶數}`, R`a=b\text{（但し $x>0$）}`, R`\mathbb{R}_{>0}`, R`\mathbb{Z}_{\geq 0}`, R`\mathop{\mathrm{Res}}_{z=0}f(z)`, R`\mathop{\rm lim}_{x\to0}f(x)`, R`\mathfrak{gl}_n`, R`\mathfrak{sl}_2(\mathbb C)`, R`\complement A`, R`\tfrac12`, R`\mathbb Z/p\mathbb Z`, R`\int_0^1 f(x)\,\mathrm dx`],
 集合論理: [R`x \in A \cap B`, R`A \subset B`, R`A \subseteq B`, R`A \cup B`, R`A \setminus B`, R`\forall x \in X`, R`\exists y`, R`P \Rightarrow Q`, R`P \Leftrightarrow Q`, R`P \iff Q`, R`\{ x \in X \mid f(x) = 0 \}`, R`\{x : x>0\}`, R`\bigcup_{i \in I} U_i`, R`\bigcap_{n=1}^\infty A_n`, R`X \times Y`, R`f|_U`, R`f \colon X \hookrightarrow Y`, R`f \colon X \twoheadrightarrow Y`, R`A \sqcup B`, R`2^{\aleph_0}`, R`\lnot P`, R`P \land Q`, R`P \lor Q`, R`x \notin A`, R`\emptyset`, R`|A| \le |B|`, R`f^{-1}(V)`, R`g \circ f`, R`\mathrm{id}_X`, R`x \sim y`, R`X / \sim`, R`[x]`],
 代數: [R`M \otimes_A N`, R`M \oplus N`, R`\bigoplus_{i} M_i`, R`\prod_{p} \mathbb{Z}_p`, R`\mathbb{Z}/n\mathbb{Z}`, R`G/H`, R`[G : H]`, R`N \triangleleft G`, R`\langle x, y \rangle`, R`\operatorname{Hom}_A(M, N)`, R`\mathrm{Hom}(M,N)`, R`\operatorname{Ext}^i_A(M,N)`, R`\operatorname{Tor}_i(M,N)`, R`\mathfrak{p}`, R`A_{\mathfrak{p}}`, R`k[x_1, \dots, x_n]`, R`K(\alpha)`, R`\operatorname{Gal}(L/K)`, R`\mathrm{GL}_n(k)`, R`\mathcal{O}_X`, R`\operatorname{Spec} A`, R`\varprojlim_n A/I^n`, R`\varinjlim M_i`, R`\det(A)`, R`\operatorname{tr} A`, R`A^{T}`, R`A^{\top}`, R`V^{*}`, R`V^\vee`, R`\hat{A}`, R`\bar{k}`, R`\tilde{X}`, R`\overline{\mathbb{Q}}`, R`a \equiv b \pmod{n}`, R`a \mid b`, R`a \nmid b`, R`\dim_k V`, R`\gcd(a,b)`, R`\deg f`, R`\binom{n}{k}`, R`n!`, R`\bigwedge^k V`, R`\partial_n \circ \partial_{n+1} = 0`, R`H_n(X;\mathbb{Z})`, R`\pi_1(X,x_0)`, R`0 \to A \to B \to C \to 0`, R`A \xrightarrow{f} B`, R`A \xleftarrow{g} B`, R`X \simeq Y`, R`X \approx Y`, R`\mathbb{F}_q^\times`, R`\mathscr{F}`, R`\mathbf{Set}`, R`\alpha \wedge \beta`],
 解析: [R`\lim_{x \to 0} \frac{\sin x}{x} = 1`, R`\lim_{n\to\infty} a_n`, R`\limsup_{n} a_n`, R`\sup_{x \in X} |f(x)|`, R`\inf A`, R`\max(a,b)`, R`\int_a^b f(x)\,dx`, R`\iint_D f \, dx\,dy`, R`\oint_C f(z)\,dz`, R`\int_{\mathbb{R}^n} |f|^p \, d\mu`, R`\frac{\partial u}{\partial t} = \Delta u`, R`\frac{\partial^2 u}{\partial x^2}`, R`f'(x)`, R`f''(x)`, R`f^{(n)}(x)`, R`\dot{x}`, R`\ddot{x}`, R`\nabla f`, R`\|x\|`, R`\|f\|_{L^p}`, R`\left\| x \right\|_p`, R`|x - y| < \varepsilon`, R`e^{i\theta}`, R`\exp(x)`, R`\log x`, R`\sin^2 x + \cos^2 x = 1`, R`\sum_{n=0}^\infty \frac{x^n}{n!}`, R`\prod_{n=1}^{\infty}(1 - q^n)`, R`f * g`, R`O(x^2)`, R`o(1)`, R`x \ll y`, R`a \gg b`, R`\hat{f}(\xi)`, R`\langle f, g \rangle`, R`L^2(\mathbb{R})`, R`C^\infty(M)`, R`\operatorname{Re} z`, R`\operatorname{Im} z`, R`\overline{z}`, R`\sqrt{x^2+y^2}`, R`\sqrt[n]{x}`, R`\lfloor x \rfloor`, R`\lceil x \rceil`, R`f \sim g`, R`x \pm y`, R`a \propto b`, R`\int f\,d\mu`, R`\frac{d}{dx} f(x)`, R`\left. f \right|_{x=0}`, R`\varepsilon > 0`, R`0 < |x-a| < \delta`, R`a \le b < c`],
 組み: [R`f(x) = \begin{cases} 1 & x > 0 \\ 0 & x \le 0 \end{cases}`, R`\begin{pmatrix} a & b \\ c & d \end{pmatrix}`, R`\begin{vmatrix} a & b \\ c & d \end{vmatrix}`, R`\begin{bmatrix} a \\ b \end{bmatrix}`, R`\begin{aligned} a &= b \\ &= c \end{aligned}`, R`\underbrace{1+\dots+1}_{n}`, R`\overbrace{a+b}^{c}`, R`a = b \text{ かつ } c = d`, R`x_{i_1}, \dots, x_{i_k}`, R`\sum_{\substack{i<j \\ i \ne k}} a_{ij}`, R`a := b`, R`a \stackrel{\mathrm{def}}{=} b`, R`\cfrac{1}{1+\cfrac{1}{x}}`, R`\overrightarrow{AB}`, R`\vec{x}`, R`\mathbf{x}`, R`\boldsymbol{\alpha}`, R`\widehat{ABC}`, R`\widetilde{X}`, R`\therefore a=b`, R`\cdots`, R`\vdots`, R`\quad a`, R`\square`, R`{}_2F_1(a,b;c;z)`, R`\{a_n\}_{n \in \mathbb{N}}`, R`(a_n)_{n\ge 1}`, R`\Gamma(s) = \int_0^\infty t^{s-1} e^{-t}\,dt`, R`\zeta(s) = \sum_{n=1}^\infty n^{-s}`, R`x \mapsto x^2`, R`\langle\cdot,\cdot\rangle`, R`\bigl( a \bigr)`, R`\Bigl[ \frac{a}{b} \Bigr]`, R`\displaystyle \sum_{i} a_i`],
};

// 上の物を組み合はせた、本の中の式
export const HONBUN = [R`\forall \varepsilon > 0\ \exists \delta > 0\ \forall x \in A : |x-a|<\delta \Rightarrow |f(x)-f(a)|<\varepsilon`,
  R`\exists! x \in X`,
  R`\exists x \in X \text{ s.t. } f(x)=0`,
  R`f^{-1}(U) = \{ x \in X \mid f(x) \in U \}`,
  R`\bigcup_{\lambda \in \Lambda} U_\lambda`,
  R`X = \bigsqcup_{i=1}^n X_i`,
  R`\lim_{\substack{x \to 0 \\ x > 0}} f(x)`,
  R`\lim_{x \to +0} f(x)`,
  R`\lim_{x\to a-0}f(x)`,
  R`\left(\sum_{k=1}^n a_k b_k\right)^2 \le \left(\sum_{k=1}^n a_k^2\right)\left(\sum_{k=1}^n b_k^2\right)`,
  R`\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}`,
  R`\int_0^1 \int_0^{x} f(x,y)\,dy\,dx`,
  R`\iint_{D} f(x,y)\,dx\,dy`,
  R`\int \frac{dx}{x} = \log |x| + C`,
  R`\int_\gamma \frac{f(z)}{z-a}\,dz = 2\pi i f(a)`,
  R`\frac{1}{2\pi i}\oint_{|z-a|=r}\frac{f(z)}{(z-a)^{n+1}}\,dz`,
  R`d\omega = 0`,
  R`\int_M d\omega = \int_{\partial M} \omega`,
  R`\int_X f(x)\,d\mu(x)`,
  R`\int_\Omega |\nabla u|^2\,dx`,
  R`\Delta u = \sum_{i=1}^{n} \frac{\partial^2 u}{\partial x_i^2}`,
  R`u_t - \Delta u = f`,
  R`-\Delta u = \lambda u`,
  R`\hat{f}(\xi) = \int_{\mathbb{R}} f(x) e^{-2\pi i x\xi}\,dx`,
  R`\|Tf\|_{L^q} \le C \|f\|_{L^p}`,
  R`\frac{1}{p}+\frac{1}{q}=1`,
  R`\sup_{\|x\| \le 1} \|Tx\|`,
  R`\langle Tx, y\rangle = \langle x, T^*y\rangle`,
  R`L^p(\Omega) \subset L^q(\Omega)`,
  R`f \in C_c^\infty(\Omega)`,
  R`W^{k,p}(\Omega)`,
  R`H^1_0(\Omega)`,
  R`\mathcal{F}\colon \mathcal{S}(\mathbb{R}^n) \to \mathcal{S}(\mathbb{R}^n)`,
  R`\mathcal{O}_{X,x}/\mathfrak{m}_x`,
  R`\mathfrak{p} \in \operatorname{Spec} A`,
  R`\operatorname{Hom}_{\mathcal{O}_X}(\mathcal{F},\mathcal{G})`,
  R`R^i f_* \mathcal{F}`,
  R`f^*\mathcal{G}`,
  R`f^{-1}\mathcal{G}`,
  R`0 \to \mathcal{F}' \to \mathcal{F} \to \mathcal{F}'' \to 0`,
  R`H^i(X,\mathcal{F}) \cong \check{H}^i(\mathfrak{U},\mathcal{F})`,
  R`\operatorname{Ext}^1_{\mathbb{Z}}(\mathbb{Z}/n\mathbb{Z},\mathbb{Z})`,
  R`M \otimes_A N \cong N \otimes_A M`,
  R`(M \otimes N) \otimes P \cong M \otimes (N \otimes P)`,
  R`V = W \oplus W^\perp`,
  R`\dim V = \dim \ker f + \dim \operatorname{im} f`,
  R`\operatorname{rank} A + \dim \ker A = n`,
  R`\det(AB) = \det A \det B`,
  R`\det(A - \lambda I) = 0`,
  R`{}^t A A = I`,
  R`{}^t(AB) = {}^tB\,{}^tA`,
  R`A^* = \overline{{}^tA}`,
  R`\operatorname{tr}(AB)=\operatorname{tr}(BA)`,
  R`P^{-1}AP = \begin{pmatrix}\lambda_1 & & \\ & \ddots & \\ & & \lambda_n\end{pmatrix}`,
  R`|G| = [G:H]\,|H|`,
  R`G/\ker f \cong \operatorname{im} f`,
  R`H \triangleleft G`,
  R`gHg^{-1} = H`,
  R`a \equiv b \pmod{p}`,
  R`a^{p-1} \equiv 1 \pmod p`,
  R`\left(\frac{a}{p}\right) = (-1)^{\frac{p-1}{2}}`,
  R`\varphi(n) = n\prod_{p \mid n}\left(1-\frac{1}{p}\right)`,
  R`\sum_{d \mid n}\mu(d) = 0`,
  R`\zeta(s)=\prod_p \frac{1}{1-p^{-s}}`,
  R`\mathbb{Q}(\sqrt{2})`,
  R`[K:\mathbb{Q}] = n`,
  R`\operatorname{Gal}(\overline{\mathbb{Q}}/\mathbb{Q})`,
  R`K[X]/(f(X))`,
  R`X^2+Y^2=Z^2`,
  R`(a,b)=1`,
  R`(x_1,\ldots,x_n) \in k^n`,
  R`\mathbb{P}^n_k`,
  R`\mathbb{A}^1`,
  R`[x_0:\cdots:x_n]`,
  R`\pi_1(S^1) \cong \mathbb{Z}`,
  R`\tilde{H}_n(S^n)`,
  R`H_n(X,A;\mathbb{Z})`,
  R`\chi(X)=\sum_i (-1)^i b_i`,
  R`f \simeq g`,
  R`f_* \colon \pi_1(X,x_0) \to \pi_1(Y,f(x_0))`,
  R`S^{n-1} \hookrightarrow D^n`,
  R`X \times_S Y`,
  R`\overline{A} = A`,
  R`A^\circ`,
  R`A^c`,
  R`\partial A = \overline{A}\setminus A^\circ`,
  R`\mathfrak{P}(X)`,
  R`\{1,2,\dots,n\}`,
  R`\{x_n\}_{n=1}^\infty`,
  R`x_n \to x\ (n \to \infty)`,
  R`a_n = O(n^{-1})`,
  R`f(x) \sim g(x) \quad (x\to\infty)`,
  R`\omega \wedge d\omega`,
  R`df = \sum_i \frac{\partial f}{\partial x_i}dx_i`,
  R`\left.\frac{\partial f}{\partial x}\right|_{x=a}`,
  R`\left[\frac{x^2}{2}\right]_0^1`,
  R`[X,Y]=XY-YX`,
  R`\nabla_X Y`,
  R`g_{ij}`,
  R`\Gamma^k_{ij}`,
  R`R_{ijkl}`,
  R`T_pM`,
  R`T^*M`,
  R`\bigwedge^2 V^*`,
  R`\mathrm{SL}_2(\mathbb{Z})`,
  R`\begin{pmatrix}a&b\\c&d\end{pmatrix}\cdot z = \frac{az+b}{cz+d}`,
  R`|z|^2 = z\bar z`,
  R`\operatorname{Re} z > 0`,
  R`\mathbf{x}\cdot\mathbf{y}`,
  R`\mathbf{x}=(x_1,\dots,x_n)`,
  R`P(A \mid B) = \frac{P(A \cap B)}{P(B)}`,
  R`E[X] = \int x\,dP`,
  R`X \sim N(\mu,\sigma^2)`,
  R`\mathrm{Var}(X)=E[X^2]-E[X]^2`,
  R`\binom{n}{k}=\frac{n!}{k!(n-k)!}`,
  R`(1+x)^n=\sum_{k=0}^n \binom{n}{k}x^k`,
  R`f(x)=\sum_{n=0}^{\infty}\frac{f^{(n)}(a)}{n!}(x-a)^n`,
  R`e=\lim_{n\to\infty}\left(1+\frac1n\right)^n`,
  R`a_0+\cfrac{1}{a_1+\cfrac{1}{a_2}}`,
  R`x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}`,
  R`\cos(x+y)=\cos x\cos y-\sin x\sin y`,
  R`e^{i\pi}+1=0`,
  R`\sqrt{1+\sqrt{2}}`,
  R`\aleph_0 < 2^{\aleph_0}`,
  R`\mathrm{ZFC} \vdash \varphi`,
  R`\mathcal{M} \models \varphi`,
  R`\neg(P \land Q) \iff \neg P \lor \neg Q`,
  R`f\colon X\to Y,\ x\mapsto f(x)`,
  R`F\colon \mathbf{Set}\to\mathbf{Ab}`,
  R`\operatorname{Hom}(F(X),Y)\cong\operatorname{Hom}(X,G(Y))`,
  R`\operatorname{Hom}(-,X)`,
  R`\mathcal{C}^{\mathrm{op}}`,
  R`\eta\colon 1_{\mathcal C}\Rightarrow GF`,
  R`F \dashv G`,
  R`\varinjlim_{i\in I} M_i`,
  R`x \in \bigcap_{n} A_n`,
  R`\max_{1\le i\le n}|x_i|`,
  R`\{x\in\mathbb{R}:|x|<1\}`,
  R`]a,b[`,
  R`[0,\infty)`,
  R`(-\infty,a]`,
  R`\square\ `,
  R`\mathbb{1}_A`,
  R`1_A(x)`,
  R`f\restriction_A`,
  R`a\le b\ \text{かつ}\ b\le a\ \text{ならば}\ a=b`,
  R`\underset{x\in X}{\operatorname{argmin}} f(x)`,
  R`A\overset{\sim}{\longrightarrow}B`,
  R`A\rightleftarrows B`,
  R`x\in A\iff x\in B`,
  R`\overline{\mathrm{M}}_{g,n}`,
  R`\frac{d^2y}{dx^2}+y=0`,
  R`y''+y=0`,
  R`\dot{x}=Ax`,
  R`\partial_t u+u\partial_x u=0`,
  R`\vec{a}\times\vec{b}`,
  R`\operatorname{div}\mathbf{E}=\rho`,
  R`\oint_C \mathbf{F}\cdot d\mathbf{r}`,
  R`\prod_{i<j}(x_i-x_j)`,
  R`\sum_{i,j=1}^n a_{ij}x_ix_j`,
  R`\sum_{\sigma\in S_n}\operatorname{sgn}(\sigma)\prod_{i=1}^n a_{i\sigma(i)}`,
  R`\{\{a\},\{a,b\}\}`,
  R`\emptyset\ne A\subset\mathbb{R}`,
  R`A\triangle B`,
  R`A \not\subset B`,
  R`x\not=y`,
  R`\min\{a,b\}`,
  R`\#A`,
  R`\operatorname{card}A`,
  R`|A|=\infty`,
  R`f=O(g)`,
  R`\lvert x\rvert`,
  R`10^{-3}`,
  R`3.14`,
  R`1{,}000`,
  R`50\%`,
  R`90^\circ`,
  R`x'`,
  R`x_1'`,
  R`f'_n(x)`,
  R`\alpha\beta`,
  R`a/b`,
  R`\tfrac12`,
  R`(f\circ g)'(x)=f'(g(x))g'(x)`,
  R`\log_2 8=3`,
  R`\log(1+x)\le x`,
  R`\sin\frac{\pi}{2}`,
  R`\arctan x`,
  R`\ln x`];
