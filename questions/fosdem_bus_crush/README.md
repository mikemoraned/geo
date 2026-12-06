# Idea

When visiting Fosdem it is common to get stuck in the "Fosdem Bus Crush" which is when the bus gets full and you can't get on and/or you are crushed. Ideally you'd get on the bus sufficiently close to the venue to not take ages, but also so you can get a seat.

# Straw Man

1. Get Brussels City border from Overture Maps
2. H3 bin it to get centers of cells spread across the city
3. Use stadiamaps to find busses which go from those centers to Campus, arriving by 9:00 on Saturday morning
4. Dedupe those routes to find the unique set of stops used and how many busses stop there and when
5. Build a voronoi map of Brussels with those stops as the centers
6. From Overture Maps places, find all hotels in Brussels
7. Assign each hotel to the voronoi cell
8. Count hotels per cell and then normalise to a proportion; we treat this as a proxy for likelihood of people staying there
9. Run multiple Monte-carlo simulations of each morning:
  1. Start each day with total number of people assigned proportionally to each cell based on proportion above
  2. Run multiple simulated journeys, using the routes from above, replaying them. At each stop:
    * if there are any people left waiting, and the bus is not full
    * then the chance of someone getting on is also the cell proportion
  3. Accumulate the stop id at which the bus becomes full (we assume the bus never empties until it reaches the Campus), and how many people were left in the cell at end of the day (who didn't manage to catch the bus)
10. Create a couple of heatmaps which show (on maps):
  * In what proportion of simulations did a particular stop have a bus become full?
  * What was the min/mean/max number of people left in each cell at end of the simulation
