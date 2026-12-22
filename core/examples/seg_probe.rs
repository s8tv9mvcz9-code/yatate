fn main() {
    for a in std::env::args().skip(1) {
        println!(
            "{a} → {}",
            yatate_core::bunsetsu::commit(&yatate_core::bunsetsu::segment(&a))
        );
    }
}
