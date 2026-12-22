# Current Slice: Show Water bodies in the App

### Target

To give context on crossing points and ground them in reality, it's time to start actually showing water! As author of the App I've always understood what the crossing points mean, but as a real App it needs to be more obvious.

Ideally we'd show all water bodies in the local area. However, the minimum requirement is to show the water bodies that correspond to the crossing points i.e. those which intersect.

### Straw Man

#### Derivation

This should be do-able by adding extra layers to the existing protomap. There should be a layer which is derived from crossing ids; the id contains an embedded pointer to the GERS id from which the crossing was derived. This makes it possible to join back to the OvertureMaps extract to get the water body geometry.

Some normalisation is perhaps required e.g. apply a union of all water bodies found so that we don't end up with wasted info in the map. This is where it *may* make sense to derive a normalised dataset in silver which is this normalisation applied to all water bodies in OvertureMaps for each country. It'd have to retain the one-to-many relationship to GERs id so that it could be joined to.

If such a normalisation was present then it'd make it easier to have a map of all water bodies, regardless of whether they mapped to a crossing. However the priority, if there is any difficulty, is to bias towards ensuring crossing-related bodies are retained and displayed.

#### Live fetching and display

All display should go through the Crux Actions and View as we do now with train lines i.e. we ask for water bodies in current area and then display them view the View.

The visual display should be simple e.g. a filled cross-hatched area. We shoudl probably color it blue for obvious reasons, and also now take the opportunity to the color train lines differently as well. This is needed now that we are putting more visual complexity in the display.

Priority of processing and display should still be given to deriving / showing position, and making predictions.

