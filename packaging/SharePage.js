// Safari runs this in the page that is open when Russ.MD is chosen in its Share menu, and
// gives the extension (crates/share) what it returns. It reads three things and changes
// nothing: the page's address, its title, and the words selected in it, as many as the
// bookmark that saves a page takes (`BOOKMARK` in crates/core/src/address.rs).
//
// Safari looks for an object of this name.
var ExtensionPreprocessingJS = {
  run: function (to) {
    to.completionFunction({
      address: String(document.URL),
      title: String(document.title),
      words: Array.from(String(window.getSelection() || "")).slice(0, 4000).join(""),
    });
  },
};
