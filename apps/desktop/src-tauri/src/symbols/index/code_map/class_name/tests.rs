use super::class_of;

#[test]
fn the_class_is_what_the_symbol_says() {
    let table = [
        ("MmcFs::open", Some("MmcFs")),
        ("elektron::MidiRpcRequest::vfunc_1", Some("MidiRpcRequest")),
        ("Value<Digi::song_t>::vfunc_0", Some("Value")),
        ("Outer::~Inner::ctor_dtor", Some("Inner")),
        (
            "std::_Sp_counted_ptr_inplace<NameView,_std::allocator<NameView>,_(__gnu_cxx::_Lock_policy)0>::ctor_dtor",
            Some("NameView"),
        ),
        (
            "std::_Sp_counted_ptr<demo::Worker*,_(__gnu_cxx::_Lock_policy)0>::vfunc_0",
            Some("Worker"),
        ),
        ("std::vector<int>::push_back", None),
        ("std::terminate", None),
        ("dsp.stage.fn.divide", None),
        ("plain_function", None),
    ];
    for (name, class) in table {
        assert_eq!(class_of(name), class, "{name}");
    }
}
